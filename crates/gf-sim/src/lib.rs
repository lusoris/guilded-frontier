//! Authoritative, 100% deterministic simulation core for Guilded Frontier.
//!
//! Zero engine dependencies, zero sockets, zero filesystem I/O, zero OS wall clock.

pub mod inventory;
pub mod market;
pub mod rng;
pub mod vein;

use gf_data::{GameData, SecurityTier};
use gf_types::{
    AccountHandle, AuctionId, ClassId, EntityId, FactionId, ItemUuid, LineageId, Pos3, RegionId,
    SettlementId, Tick,
};
use inventory::{InventoryError, ItemInstance, ItemLedger, LedgerEvent};
use market::{AuctionLot, AuctionStatus, ExchangeState, MAX_AUCTIONEER_COMMISSION_BPS};
use rng::SimRng;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;
use vein::{ResourceVein, VeinDeed, VeinStatus};

/// Interaction distance for harvesting or prospecting a vein (5.0 meters).
pub const HARVEST_RANGE_MM: u64 = 5_000;

/// Starting pioneer coin stipend for playtesting and local market liquidity.
pub const STARTING_COINS: u64 = 500;

/// Maximum Ley-Fatigue before Third-Place hearth recovery is strongly incentivized.
pub const MAX_LEY_FATIGUE: u16 = 100;

/// Default Prospector `VeinDeed` validity (48 hours at 20 Hz = 3,456,000 ticks).
pub const VEIN_DEED_DURATION_TICKS: u64 = 3_456_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Actor {
    pub id: EntityId,
    pub account: AccountHandle,
    pub lineage: LineageId,
    pub class: ClassId,
    pub faction: FactionId,
    pub pos: Pos3,
    pub hp: u32,
    pub max_hp: u32,
    pub resource: u32,
    pub max_resource: u32,
    pub coins: u64,
    pub ley_fatigue: u16,
    pub cooldowns: BTreeMap<String, Tick>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SimCommand {
    Move {
        actor: EntityId,
        dx_mm: i64,
        dz_mm: i64,
    },
    UseAbility {
        actor: EntityId,
        target: EntityId,
        ability_id: String,
    },
    HarvestVein {
        actor: EntityId,
        vein_id: String,
    },
    ProspectVein {
        actor: EntityId,
        vein_id: String,
    },
    CraftRecipe {
        actor: EntityId,
        recipe_id: String,
    },
    RestAtHearth {
        actor: EntityId,
    },
    TransferItem {
        from: EntityId,
        to: EntityId,
        item_uuid: ItemUuid,
    },
    StartAuction {
        seller: EntityId,
        auctioneer: EntityId,
        item_uuid: ItemUuid,
        reserve_coins: u64,
        commission_bps: u16,
    },
    PlaceBid {
        bidder: EntityId,
        lot_id: AuctionId,
        bid_coins: u64,
    },
    AdvanceAuctionGavel {
        auctioneer: EntityId,
        lot_id: AuctionId,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SimEvent {
    ActorMoved {
        actor: EntityId,
        new_pos: Pos3,
    },
    AbilityResolved {
        actor: EntityId,
        target: EntityId,
        ability_id: String,
        damage_dealt: u32,
        heal_applied: u32,
        target_hp_after: u32,
    },
    VeinHarvested {
        actor: EntityId,
        vein_id: String,
        extracted_qty: u32,
        vein_status: VeinStatus,
        instability: u16,
    },
    VeinDeedMinted {
        actor: EntityId,
        deed: VeinDeed,
    },
    ItemCrafted {
        crafter: EntityId,
        recipe_id: String,
        output_uuid: ItemUuid,
        crafter_mark: AccountHandle,
    },
    FatigueCleared {
        actor: EntityId,
        settlement_id: SettlementId,
    },
    AuctionUpdated {
        lot: AuctionLot,
    },
    Ledger(LedgerEvent),
    CommandRejected {
        actor: EntityId,
        reason: String,
    },
}

#[derive(Debug, Error)]
pub enum SimError {
    #[error("unknown region {0:?}")]
    UnknownRegion(RegionId),
    #[error("unknown class {0:?}")]
    UnknownClass(ClassId),
    #[error("entity {0:?} already exists")]
    DuplicateEntity(EntityId),
    #[error(transparent)]
    Inventory(#[from] InventoryError),
}

#[derive(Debug, Clone)]
pub struct SimWorld {
    pub region_id: RegionId,
    pub tick: Tick,
    pub rng: SimRng,
    pub actors: BTreeMap<EntityId, Actor>,
    pub veins: BTreeMap<String, ResourceVein>,
    pub deeds: BTreeMap<ItemUuid, VeinDeed>,
    pub ledger: ItemLedger,
    pub exchange: ExchangeState,
}

impl SimWorld {
    pub fn new(region_id: RegionId, seed: u64, data: &GameData) -> Result<Self, SimError> {
        let region = data
            .regions
            .get(&region_id)
            .ok_or(SimError::UnknownRegion(region_id))?;

        let mut veins = BTreeMap::new();
        for vein_def in &region.veins {
            veins.insert(vein_def.id.clone(), ResourceVein::from_def(vein_def));
        }

        Ok(Self {
            region_id,
            tick: Tick(0),
            rng: SimRng::new(seed),
            actors: BTreeMap::new(),
            veins,
            deeds: BTreeMap::new(),
            ledger: ItemLedger::default(),
            exchange: ExchangeState::default(),
        })
    }

    pub fn spawn_actor(
        &mut self,
        id: EntityId,
        account: AccountHandle,
        identity: (LineageId, ClassId, FactionId),
        pos: Pos3,
        data: &GameData,
    ) -> Result<(), SimError> {
        let (lineage, class, faction) = identity;
        if self.actors.contains_key(&id) {
            return Err(SimError::DuplicateEntity(id));
        }
        let class_def = data
            .classes
            .get(&class)
            .ok_or(SimError::UnknownClass(class))?;
        self.actors.insert(
            id,
            Actor {
                id,
                account,
                lineage,
                class,
                faction,
                pos,
                hp: class_def.base_hp,
                max_hp: class_def.base_hp,
                resource: class_def.base_resource,
                max_resource: class_def.base_resource,
                coins: STARTING_COINS,
                ley_fatigue: 0,
                cooldowns: BTreeMap::new(),
            },
        );
        Ok(())
    }

    pub fn step(&mut self, commands: &[SimCommand], data: &GameData) -> Vec<SimEvent> {
        self.tick = self.tick.next();
        let mut events = Vec::new();

        for cmd in commands {
            match cmd {
                SimCommand::Move {
                    actor,
                    dx_mm,
                    dz_mm,
                } => self.handle_move(*actor, *dx_mm, *dz_mm, data, &mut events),
                SimCommand::UseAbility {
                    actor,
                    target,
                    ability_id,
                } => self.handle_ability(*actor, *target, ability_id, data, &mut events),
                SimCommand::HarvestVein { actor, vein_id } => {
                    self.handle_harvest(*actor, vein_id, data, &mut events);
                }
                SimCommand::ProspectVein { actor, vein_id } => {
                    self.handle_prospect(*actor, vein_id, &mut events);
                }
                SimCommand::CraftRecipe { actor, recipe_id } => {
                    self.handle_craft(*actor, recipe_id, data, &mut events);
                }
                SimCommand::RestAtHearth { actor } => {
                    self.handle_rest(*actor, data, &mut events);
                }
                SimCommand::TransferItem {
                    from,
                    to,
                    item_uuid,
                } => self.handle_transfer(*from, *to, *item_uuid, &mut events),
                SimCommand::StartAuction {
                    seller,
                    auctioneer,
                    item_uuid,
                    reserve_coins,
                    commission_bps,
                } => self.handle_start_auction(
                    *seller,
                    *auctioneer,
                    *item_uuid,
                    *reserve_coins,
                    *commission_bps,
                    data,
                    &mut events,
                ),
                SimCommand::PlaceBid {
                    bidder,
                    lot_id,
                    bid_coins,
                } => self.handle_place_bid(*bidder, *lot_id, *bid_coins, &mut events),
                SimCommand::AdvanceAuctionGavel { auctioneer, lot_id } => {
                    self.handle_advance_gavel(*auctioneer, *lot_id, &mut events);
                }
            }
        }

        events
    }

    fn handle_move(
        &mut self,
        actor_id: EntityId,
        dx_mm: i64,
        forward_mm: i64,
        data: &GameData,
        events: &mut Vec<SimEvent>,
    ) {
        let Some(actor) = self.actors.get_mut(&actor_id) else {
            return;
        };
        let Some(class_def) = data.classes.get(&actor.class) else {
            return;
        };
        actor.pos = actor
            .pos
            .step_clamped(dx_mm, forward_mm, class_def.move_speed_mm_per_tick);
        events.push(SimEvent::ActorMoved {
            actor: actor_id,
            new_pos: actor.pos,
        });
    }

    fn handle_ability(
        &mut self,
        actor_id: EntityId,
        target_id: EntityId,
        ability_id: &str,
        data: &GameData,
        events: &mut Vec<SimEvent>,
    ) {
        let (actor_class, actor_pos, actor_res, cd_ready) = match self.actors.get(&actor_id) {
            Some(a) if a.hp > 0 => {
                let ready = a
                    .cooldowns
                    .get(ability_id)
                    .is_none_or(|ready_tick| self.tick >= *ready_tick);
                (a.class, a.pos, a.resource, ready)
            }
            _ => return,
        };

        let Some(ability) = data.find_ability(actor_class, ability_id) else {
            events.push(SimEvent::CommandRejected {
                actor: actor_id,
                reason: format!("unknown ability '{ability_id}' for class {actor_class:?}"),
            });
            return;
        };

        // Enforce Charter Truce inside SafeCore settlements for offensive abilities.
        if ability.base_damage > 0 {
            if let Some(settlement) = data.find_settlement(self.region_id, actor_pos) {
                if settlement.security_tier == SecurityTier::SafeCore {
                    events.push(SimEvent::CommandRejected {
                        actor: actor_id,
                        reason: format!("Charter Truce forbids combat inside {}", settlement.name),
                    });
                    return;
                }
            }
        }

        if !cd_ready {
            events.push(SimEvent::CommandRejected {
                actor: actor_id,
                reason: format!("ability '{ability_id}' on cooldown"),
            });
            return;
        }
        if actor_res < ability.resource_cost {
            events.push(SimEvent::CommandRejected {
                actor: actor_id,
                reason: "insufficient resource".to_string(),
            });
            return;
        }

        let Some(target_pos) = self.actors.get(&target_id).map(|t| t.pos) else {
            events.push(SimEvent::CommandRejected {
                actor: actor_id,
                reason: "target not found".to_string(),
            });
            return;
        };

        if !actor_pos.within_range_2d(target_pos, ability.range_mm) {
            events.push(SimEvent::CommandRejected {
                actor: actor_id,
                reason: "target out of range".to_string(),
            });
            return;
        }

        if let Some(caster) = self.actors.get_mut(&actor_id) {
            caster.resource = caster.resource.saturating_sub(ability.resource_cost);
            caster.cooldowns.insert(
                ability.id.clone(),
                self.tick.advancing(u64::from(ability.cooldown_ticks)),
            );
        }

        if let Some(target) = self.actors.get_mut(&target_id) {
            target.hp = target
                .hp
                .saturating_sub(ability.base_damage)
                .saturating_add(ability.base_heal)
                .min(target.max_hp);
            events.push(SimEvent::AbilityResolved {
                actor: actor_id,
                target: target_id,
                ability_id: ability.id.clone(),
                damage_dealt: ability.base_damage,
                heal_applied: ability.base_heal,
                target_hp_after: target.hp,
            });
        }
    }

    fn handle_harvest(
        &mut self,
        actor_id: EntityId,
        vein_id: &str,
        data: &GameData,
        events: &mut Vec<SimEvent>,
    ) {
        let Some(actor_pos) = self.actors.get(&actor_id).map(|a| a.pos) else {
            return;
        };
        let Some(vein) = self.veins.get_mut(vein_id) else {
            events.push(SimEvent::CommandRejected {
                actor: actor_id,
                reason: format!("unknown vein '{vein_id}'"),
            });
            return;
        };

        if !actor_pos.within_range_2d(vein.pos, HARVEST_RANGE_MM) {
            events.push(SimEvent::CommandRejected {
                actor: actor_id,
                reason: "too far from vein".to_string(),
            });
            return;
        }

        let (extracted, status) = vein.harvest();
        let instability = vein.instability;
        let output_item_id = vein.output_item_id.clone();

        if extracted > 0 {
            if let Some(actor) = self.actors.get_mut(&actor_id) {
                actor.ley_fatigue = actor.ley_fatigue.saturating_add(3).min(MAX_LEY_FATIGUE);
            }
            let max_durability = data
                .items
                .get(&output_item_id)
                .map_or(0, |i| i.max_durability);
            let uuid = ItemUuid::from_u128(self.rng.next_u128());
            let instance = ItemInstance {
                uuid,
                def_id: output_item_id,
                owner: actor_id,
                durability: max_durability,
                quantity: extracted,
                crafter_mark: None,
                escrowed: false,
            };
            if let Ok(ledger_ev) =
                self.ledger
                    .mint(self.tick, instance, format!("harvest:{vein_id}"))
            {
                events.push(SimEvent::Ledger(ledger_ev));
            }
        }

        events.push(SimEvent::VeinHarvested {
            actor: actor_id,
            vein_id: vein_id.to_string(),
            extracted_qty: extracted,
            vein_status: status,
            instability,
        });
    }

    fn handle_prospect(&mut self, actor_id: EntityId, vein_id: &str, events: &mut Vec<SimEvent>) {
        let Some((actor_pos, account)) = self
            .actors
            .get(&actor_id)
            .map(|a| (a.pos, a.account.clone()))
        else {
            return;
        };
        let Some(vein) = self.veins.get_mut(vein_id) else {
            events.push(SimEvent::CommandRejected {
                actor: actor_id,
                reason: format!("unknown vein '{vein_id}'"),
            });
            return;
        };
        if !actor_pos.within_range_2d(vein.pos, HARVEST_RANGE_MM) {
            events.push(SimEvent::CommandRejected {
                actor: actor_id,
                reason: "too far to prospect vein".to_string(),
            });
            return;
        }
        if vein.deed_uuid.is_some() {
            events.push(SimEvent::CommandRejected {
                actor: actor_id,
                reason: format!("vein '{vein_id}' already has an active Prospector Deed"),
            });
            return;
        }

        let deed_uuid = ItemUuid::from_u128(self.rng.next_u128());
        let deed = VeinDeed {
            deed_uuid,
            vein_id: vein_id.to_string(),
            discoverer: account.clone(),
            expires_at_tick: self.tick.advancing(VEIN_DEED_DURATION_TICKS),
        };
        vein.deed_uuid = Some(deed_uuid);
        vein.surveyed_by = Some(actor_id);
        self.deeds.insert(deed_uuid, deed.clone());

        let item = ItemInstance {
            uuid: deed_uuid,
            def_id: "prospector_vein_deed".to_string(),
            owner: actor_id,
            durability: 1,
            quantity: 1,
            crafter_mark: Some(account),
            escrowed: false,
        };
        if let Ok(ledger_ev) = self
            .ledger
            .mint(self.tick, item, format!("prospect_deed:{vein_id}"))
        {
            events.push(SimEvent::Ledger(ledger_ev));
        }
        events.push(SimEvent::VeinDeedMinted {
            actor: actor_id,
            deed,
        });
    }

    fn handle_craft(
        &mut self,
        actor_id: EntityId,
        recipe_id: &str,
        data: &GameData,
        events: &mut Vec<SimEvent>,
    ) {
        let Some(recipe) = data.recipes.get(recipe_id) else {
            events.push(SimEvent::CommandRejected {
                actor: actor_id,
                reason: format!("unknown recipe '{recipe_id}'"),
            });
            return;
        };

        let Some((coins, account)) = self
            .actors
            .get(&actor_id)
            .map(|a| (a.coins, a.account.clone()))
        else {
            return;
        };

        let sink = u64::from(recipe.coin_sink);
        if coins < sink {
            events.push(SimEvent::CommandRejected {
                actor: actor_id,
                reason: "insufficient coins for crafting fee".to_string(),
            });
            return;
        }

        // Pre-verify all materials exist before mutating state (atomic crafting).
        for (input_id, req_qty) in &recipe.inputs {
            let owned_qty: u32 = self
                .ledger
                .owned_by(actor_id)
                .into_iter()
                .filter(|i| !i.escrowed && i.def_id == *input_id)
                .map(|i| i.quantity)
                .sum();
            if owned_qty < *req_qty {
                events.push(SimEvent::CommandRejected {
                    actor: actor_id,
                    reason: format!("missing crafting material '{input_id}' (need {req_qty})"),
                });
                return;
            }
        }

        // Consume materials + deduct coin sink.
        for (input_id, req_qty) in &recipe.inputs {
            if let Some(burn_events) = self.ledger.consume_materials(
                self.tick,
                actor_id,
                input_id,
                *req_qty,
                &format!("craft:{recipe_id}"),
            ) {
                for ev in burn_events {
                    events.push(SimEvent::Ledger(ev));
                }
            }
        }

        if let Some(actor) = self.actors.get_mut(&actor_id) {
            actor.coins = actor.coins.saturating_sub(sink);
        }
        if sink > 0 {
            events.push(SimEvent::Ledger(LedgerEvent::CoinFlow {
                tick: self.tick,
                actor: actor_id,
                delta: -i64::try_from(sink).unwrap_or(i64::MAX),
                reason: format!("craft_sink:{recipe_id}"),
            }));
        }

        let out_uuid = ItemUuid::from_u128(self.rng.next_u128());
        let max_durability = data
            .items
            .get(&recipe.output_item_id)
            .map_or(1, |i| i.max_durability);
        let crafted = ItemInstance {
            uuid: out_uuid,
            def_id: recipe.output_item_id.clone(),
            owner: actor_id,
            durability: max_durability,
            quantity: recipe.output_qty,
            crafter_mark: Some(account.clone()),
            escrowed: false,
        };
        if let Ok(mint_ev) = self
            .ledger
            .mint(self.tick, crafted, format!("craft:{recipe_id}"))
        {
            events.push(SimEvent::Ledger(mint_ev));
        }

        events.push(SimEvent::ItemCrafted {
            crafter: actor_id,
            recipe_id: recipe_id.to_string(),
            output_uuid: out_uuid,
            crafter_mark: account,
        });
    }

    fn handle_rest(&mut self, actor_id: EntityId, data: &GameData, events: &mut Vec<SimEvent>) {
        let Some(actor_pos) = self.actors.get(&actor_id).map(|a| a.pos) else {
            return;
        };
        let Some(settlement) = data.find_settlement(self.region_id, actor_pos) else {
            events.push(SimEvent::CommandRejected {
                actor: actor_id,
                reason:
                    "must be inside a settlement with a Third-Place Hearth to clear Ley-Fatigue"
                        .to_string(),
            });
            return;
        };
        if !settlement.has_third_place_hearth {
            events.push(SimEvent::CommandRejected {
                actor: actor_id,
                reason: format!("{} has no Hearthstone Inn", settlement.name),
            });
            return;
        }
        if let Some(actor) = self.actors.get_mut(&actor_id) {
            actor.ley_fatigue = 0;
            actor.hp = actor.max_hp;
            actor.resource = actor.max_resource;
        }
        events.push(SimEvent::FatigueCleared {
            actor: actor_id,
            settlement_id: settlement.id,
        });
    }

    fn handle_transfer(
        &mut self,
        from: EntityId,
        to: EntityId,
        item_uuid: ItemUuid,
        events: &mut Vec<SimEvent>,
    ) {
        if !self.actors.contains_key(&to) {
            events.push(SimEvent::CommandRejected {
                actor: from,
                reason: "trade recipient not present".to_string(),
            });
            return;
        }

        match self.ledger.transfer_atomic(self.tick, item_uuid, from, to) {
            Ok(ev) => events.push(SimEvent::Ledger(ev)),
            Err(err) => events.push(SimEvent::CommandRejected {
                actor: from,
                reason: err.to_string(),
            }),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn handle_start_auction(
        &mut self,
        seller: EntityId,
        auctioneer: EntityId,
        item_uuid: ItemUuid,
        reserve_coins: u64,
        commission_bps: u16,
        data: &GameData,
        events: &mut Vec<SimEvent>,
    ) {
        if commission_bps > MAX_AUCTIONEER_COMMISSION_BPS {
            events.push(SimEvent::CommandRejected {
                actor: auctioneer,
                reason: format!(
                    "auctioneer commission exceeds Charter cap ({MAX_AUCTIONEER_COMMISSION_BPS} bps)"
                ),
            });
            return;
        }
        let Some(seller_pos) = self.actors.get(&seller).map(|a| a.pos) else {
            return;
        };
        if !self.actors.contains_key(&auctioneer) {
            events.push(SimEvent::CommandRejected {
                actor: seller,
                reason: "auctioneer not present".to_string(),
            });
            return;
        }
        let Some(settlement) = data.find_settlement(self.region_id, seller_pos) else {
            events.push(SimEvent::CommandRejected {
                actor: seller,
                reason: "live auctions must be hosted at a settlement Auction Stage".to_string(),
            });
            return;
        };
        if !settlement.has_live_auction_stage {
            events.push(SimEvent::CommandRejected {
                actor: seller,
                reason: format!("{} has no Live Auction Stage", settlement.name),
            });
            return;
        }

        let Some(item) = self.ledger.get(&item_uuid) else {
            events.push(SimEvent::CommandRejected {
                actor: seller,
                reason: "item not found".to_string(),
            });
            return;
        };
        let item_def_id = item.def_id.clone();
        let is_auctionable = data.items.get(&item_def_id).is_some_and(|d| d.auctionable);
        if !is_auctionable {
            events.push(SimEvent::CommandRejected {
                actor: seller,
                reason: format!("item '{item_def_id}' is not eligible for the Live Auction Stage"),
            });
            return;
        }

        if let Err(err) = self.ledger.lock_escrow(item_uuid, seller) {
            events.push(SimEvent::CommandRejected {
                actor: seller,
                reason: err.to_string(),
            });
            return;
        }

        let lot_id = self.exchange.allocate_auction_id();
        let lot = AuctionLot {
            lot_id,
            settlement_id: settlement.id,
            seller,
            auctioneer,
            item_uuid,
            item_def_id,
            reserve_coins,
            commission_bps,
            highest_bid: 0,
            highest_bidder: None,
            opened_at_tick: self.tick,
            status: AuctionStatus::Open,
        };
        self.exchange.lots.insert(lot_id, lot.clone());
        events.push(SimEvent::AuctionUpdated { lot });
    }

    fn handle_place_bid(
        &mut self,
        bidder: EntityId,
        lot_id: AuctionId,
        bid_coins: u64,
        events: &mut Vec<SimEvent>,
    ) {
        let Some((seller, prev_bidder, prev_bid, min_required)) =
            self.exchange.lots.get(&lot_id).map(|l| {
                let active = matches!(
                    l.status,
                    AuctionStatus::Open | AuctionStatus::GoingOnce | AuctionStatus::GoingTwice
                );
                let min_req = if active {
                    l.highest_bid.saturating_add(1).max(l.reserve_coins)
                } else {
                    u64::MAX
                };
                (l.seller, l.highest_bidder, l.highest_bid, min_req)
            })
        else {
            events.push(SimEvent::CommandRejected {
                actor: bidder,
                reason: "auction lot not found".to_string(),
            });
            return;
        };

        if min_required == u64::MAX {
            events.push(SimEvent::CommandRejected {
                actor: bidder,
                reason: "auction lot is closed".to_string(),
            });
            return;
        }
        if bidder == seller {
            events.push(SimEvent::CommandRejected {
                actor: bidder,
                reason: "seller cannot bid on own lot".to_string(),
            });
            return;
        }
        if bid_coins < min_required {
            events.push(SimEvent::CommandRejected {
                actor: bidder,
                reason: format!("bid must be at least {min_required} coins"),
            });
            return;
        }

        let Some(bidder_coins) = self.actors.get(&bidder).map(|a| a.coins) else {
            return;
        };
        if bidder_coins < bid_coins {
            events.push(SimEvent::CommandRejected {
                actor: bidder,
                reason: "insufficient coins for bid escrow".to_string(),
            });
            return;
        }

        // Atomic escrow swap: refund previous highest bidder, lock new bidder's coins.
        if let Some(old_bidder) = prev_bidder {
            if let Some(old_actor) = self.actors.get_mut(&old_bidder) {
                old_actor.coins = old_actor.coins.saturating_add(prev_bid);
            }
        }
        if let Some(new_actor) = self.actors.get_mut(&bidder) {
            new_actor.coins = new_actor.coins.saturating_sub(bid_coins);
        }

        if let Some(lot) = self.exchange.lots.get_mut(&lot_id) {
            lot.highest_bid = bid_coins;
            lot.highest_bidder = Some(bidder);
            // Fresh bid resets gavel countdown back to Open!
            lot.status = AuctionStatus::Open;
            events.push(SimEvent::AuctionUpdated { lot: lot.clone() });
        }
    }

    fn handle_advance_gavel(
        &mut self,
        auctioneer: EntityId,
        lot_id: AuctionId,
        events: &mut Vec<SimEvent>,
    ) {
        let Some(lot) = self.exchange.lots.get_mut(&lot_id) else {
            events.push(SimEvent::CommandRejected {
                actor: auctioneer,
                reason: "auction lot not found".to_string(),
            });
            return;
        };
        if lot.auctioneer != auctioneer {
            events.push(SimEvent::CommandRejected {
                actor: auctioneer,
                reason: "only the assigned Auctioneer may strike the gavel".to_string(),
            });
            return;
        }

        match lot.status {
            AuctionStatus::Open => {
                lot.status = AuctionStatus::GoingOnce;
                events.push(SimEvent::AuctionUpdated { lot: lot.clone() });
            }
            AuctionStatus::GoingOnce => {
                lot.status = AuctionStatus::GoingTwice;
                events.push(SimEvent::AuctionUpdated { lot: lot.clone() });
            }
            AuctionStatus::GoingTwice => {
                let seller = lot.seller;
                let item_uuid = lot.item_uuid;
                let commission_bps = lot.commission_bps;
                let final_bid = lot.highest_bid;
                let winner = lot.highest_bidder;

                if let Some(buyer) = winner {
                    lot.status = AuctionStatus::Settled;
                    let settled_lot = lot.clone();
                    let (seller_payout, commission, tax) =
                        AuctionLot::compute_payouts(final_bid, commission_bps);

                    if let Some(s) = self.actors.get_mut(&seller) {
                        s.coins = s.coins.saturating_add(seller_payout);
                    }
                    if let Some(a) = self.actors.get_mut(&auctioneer) {
                        a.coins = a.coins.saturating_add(commission);
                    }
                    if let Ok(transfer_ev) = self
                        .ledger
                        .settle_escrow_transfer(self.tick, item_uuid, seller, buyer)
                    {
                        events.push(SimEvent::Ledger(transfer_ev));
                    }
                    if tax > 0 {
                        events.push(SimEvent::Ledger(LedgerEvent::CoinFlow {
                            tick: self.tick,
                            actor: buyer,
                            delta: -i64::try_from(tax).unwrap_or(i64::MAX),
                            reason: "auction_charter_tax".to_string(),
                        }));
                    }
                    events.push(SimEvent::AuctionUpdated { lot: settled_lot });
                } else {
                    lot.status = AuctionStatus::Cancelled;
                    let cancelled_lot = lot.clone();
                    let _ = self.ledger.release_escrow(item_uuid);
                    events.push(SimEvent::AuctionUpdated { lot: cancelled_lot });
                }
            }
            AuctionStatus::Settled | AuctionStatus::Cancelled => {
                events.push(SimEvent::CommandRejected {
                    actor: auctioneer,
                    reason: "auction lot already finalized".to_string(),
                });
            }
        }
    }

    /// Deterministic 64-bit FNV-1a state digest for golden replay & desync tests.
    pub fn state_checksum(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mix = |hash: &mut u64, v: u64| {
            *hash ^= v;
            *hash = hash.wrapping_mul(0x0100_0000_01b3);
        };
        mix(&mut h, self.tick.0);
        mix(&mut h, u64::try_from(self.actors.len()).unwrap_or(u64::MAX));
        for actor in self.actors.values() {
            mix(&mut h, actor.id.0);
            mix(&mut h, u64::from_le_bytes(actor.pos.x_mm.to_le_bytes()));
            mix(&mut h, u64::from_le_bytes(actor.pos.z_mm.to_le_bytes()));
            mix(&mut h, u64::from(actor.hp));
            mix(&mut h, actor.coins);
            mix(&mut h, u64::from(actor.ley_fatigue));
        }
        for vein in self.veins.values() {
            mix(&mut h, u64::from(vein.remaining_yield));
            mix(&mut h, u64::from(vein.instability));
        }
        mix(
            &mut h,
            u64::try_from(self.ledger.total_items()).unwrap_or(u64::MAX),
        );
        h
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn load_repo_data() -> GameData {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data");
        GameData::load_and_validate(&dir).expect("repo /data must load cleanly")
    }

    fn handle(name: &str, disc: u16) -> AccountHandle {
        AccountHandle::new(name, disc).expect("valid handle")
    }

    #[test]
    fn golden_determinism_identical_runs_produce_identical_checksums() {
        let data = load_repo_data();
        let run = || {
            let mut world =
                SimWorld::new(RegionId(1), 0xDEAD_BEEF_CAFE, &data).expect("world init");
            let vein_pos = Pos3::from_meters(120, 0, 80);
            world
                .spawn_actor(
                    EntityId(1),
                    handle("Lyra", 1),
                    (
                        LineageId::Glimmerborn,
                        ClassId::Arcanist,
                        FactionId::LeyConclave,
                    ),
                    vein_pos,
                    &data,
                )
                .expect("spawn 1");
            world
                .spawn_actor(
                    EntityId(2),
                    handle("Bram", 2),
                    (
                        LineageId::Stoneborn,
                        ClassId::Forgemaster,
                        FactionId::RunicForgemasters,
                    ),
                    Pos3::from_meters(124, 0, 80),
                    &data,
                )
                .expect("spawn 2");

            let script = vec![
                SimCommand::UseAbility {
                    actor: EntityId(1),
                    target: EntityId(2),
                    ability_id: "ley_bolt".to_string(),
                },
                SimCommand::HarvestVein {
                    actor: EntityId(1),
                    vein_id: "sunspire_aether_01".to_string(),
                },
            ];

            for _ in 0..30 {
                let _ = world.step(&script, &data);
            }
            world.state_checksum()
        };
        assert_eq!(run(), run());
    }

    #[test]
    fn living_society_end_to_end_prospect_auction_commission_and_escrow() {
        let data = load_repo_data();
        let mut world = SimWorld::new(RegionId(1), 1337, &data).expect("world init");
        let hub_pos = Pos3::from_meters(0, 0, 0);
        let vein_pos = Pos3::from_meters(120, 0, 80);

        // Explorer at vein; Auctioneer & two Guild Bidders at Charter Landing plaza.
        world
            .spawn_actor(
                EntityId(1),
                handle("SoloScout", 7),
                (
                    LineageId::Sylkin,
                    ClassId::Warden,
                    FactionId::VerdantWardens,
                ),
                vein_pos,
                &data,
            )
            .expect("spawn explorer");
        world
            .spawn_actor(
                EntityId(2),
                handle("Goldtongue", 88),
                (LineageId::Valen, ClassId::Arcanist, FactionId::LeyConclave),
                hub_pos,
                &data,
            )
            .expect("spawn auctioneer");
        world
            .spawn_actor(
                EntityId(3),
                handle("GuildA", 10),
                (
                    LineageId::Stoneborn,
                    ClassId::Forgemaster,
                    FactionId::RunicForgemasters,
                ),
                hub_pos,
                &data,
            )
            .expect("spawn bidder A");
        world
            .spawn_actor(
                EntityId(4),
                handle("GuildB", 20),
                (
                    LineageId::Glimmerborn,
                    ClassId::Arcanist,
                    FactionId::LeyConclave,
                ),
                hub_pos,
                &data,
            )
            .expect("spawn bidder B");

        // 1. Solo Explorer prospects the Aether Vein -> mints Prospector Vein Deed.
        let evs = world.step(
            &[SimCommand::ProspectVein {
                actor: EntityId(1),
                vein_id: "sunspire_aether_01".to_string(),
            }],
            &data,
        );
        let deed_uuid = evs
            .iter()
            .find_map(|e| match e {
                SimEvent::VeinDeedMinted { deed, .. } => Some(deed.deed_uuid),
                _ => None,
            })
            .expect("prospect must mint deed");

        // Move explorer to Charter Landing hub plaza to consign the deed.
        if let Some(scout) = world.actors.get_mut(&EntityId(1)) {
            scout.pos = hub_pos;
        }

        // 2. Live Auctioneer opens lot (5% commission = 500 bps, reserve 100 coins).
        let open_evs = world.step(
            &[SimCommand::StartAuction {
                seller: EntityId(1),
                auctioneer: EntityId(2),
                item_uuid: deed_uuid,
                reserve_coins: 100,
                commission_bps: 500,
            }],
            &data,
        );
        let lot_id = open_evs
            .iter()
            .find_map(|e| match e {
                SimEvent::AuctionUpdated { lot } => Some(lot.lot_id),
                _ => None,
            })
            .expect("auction lot must open");

        // Verify seller cannot double-transfer the escrowed deed!
        let scam_evs = world.step(
            &[SimCommand::TransferItem {
                from: EntityId(1),
                to: EntityId(3),
                item_uuid: deed_uuid,
            }],
            &data,
        );
        assert!(
            scam_evs
                .iter()
                .any(|e| matches!(e, SimEvent::CommandRejected { .. }))
        );

        // 3. Bidding war: GuildA bids 200, GuildB outbids at 300 (GuildA refunded atomically).
        let _ = world.step(
            &[
                SimCommand::PlaceBid {
                    bidder: EntityId(3),
                    lot_id,
                    bid_coins: 200,
                },
                SimCommand::PlaceBid {
                    bidder: EntityId(4),
                    lot_id,
                    bid_coins: 300,
                },
            ],
            &data,
        );
        assert_eq!(world.actors.get(&EntityId(3)).map(|a| a.coins), Some(500));
        assert_eq!(world.actors.get(&EntityId(4)).map(|a| a.coins), Some(200));

        // 4. Auctioneer strikes gavel 3 times: GoingOnce -> GoingTwice -> Settled!
        for _ in 0..3 {
            let _ = world.step(
                &[SimCommand::AdvanceAuctionGavel {
                    auctioneer: EntityId(2),
                    lot_id,
                }],
                &data,
            );
        }

        // Deed now owned by GuildB; payouts = 300 - 15 (5% auctioneer) - 6 (2% tax) = 279 to seller.
        assert_eq!(
            world.ledger.get(&deed_uuid).map(|i| i.owner),
            Some(EntityId(4))
        );
        assert_eq!(
            world.actors.get(&EntityId(1)).map(|a| a.coins),
            Some(500 + 279)
        );
        assert_eq!(
            world.actors.get(&EntityId(2)).map(|a| a.coins),
            Some(500 + 15)
        );
    }

    #[test]
    fn crafting_stamps_permanent_crafter_mark_and_hearth_clears_fatigue() {
        let data = load_repo_data();
        let mut world = SimWorld::new(RegionId(1), 99, &data).expect("world init");
        let vein_pos = Pos3::from_meters(120, 0, 80);

        world
            .spawn_actor(
                EntityId(1),
                handle("MasterBram", 101),
                (
                    LineageId::Stoneborn,
                    ClassId::Forgemaster,
                    FactionId::RunicForgemasters,
                ),
                vein_pos,
                &data,
            )
            .expect("spawn crafter");

        // Harvest raw Aether Crystal -> raises Ley-Fatigue.
        let _ = world.step(
            &[SimCommand::HarvestVein {
                actor: EntityId(1),
                vein_id: "sunspire_aether_01".to_string(),
            }],
            &data,
        );
        assert!(
            world
                .actors
                .get(&EntityId(1))
                .is_some_and(|a| a.ley_fatigue > 0)
        );

        // Craft Stabilized Ley Tonic -> stamps crafter_mark & deducts 5 coin sink.
        let craft_evs = world.step(
            &[SimCommand::CraftRecipe {
                actor: EntityId(1),
                recipe_id: "recipe_ley_tonic_t1".to_string(),
            }],
            &data,
        );
        let crafted_uuid = craft_evs
            .iter()
            .find_map(|e| match e {
                SimEvent::ItemCrafted { output_uuid, .. } => Some(*output_uuid),
                _ => None,
            })
            .expect("craft must succeed");
        assert_eq!(
            world
                .ledger
                .get(&crafted_uuid)
                .and_then(|i| i.crafter_mark.as_ref())
                .map(ToString::to_string)
                .as_deref(),
            Some("MasterBram#0101")
        );

        // Return to Charter Landing Hearthstone Inn -> clears Ley-Fatigue.
        if let Some(a) = world.actors.get_mut(&EntityId(1)) {
            a.pos = Pos3::from_meters(0, 0, 0);
        }
        let _ = world.step(&[SimCommand::RestAtHearth { actor: EntityId(1) }], &data);
        assert_eq!(
            world.actors.get(&EntityId(1)).map(|a| a.ley_fatigue),
            Some(0)
        );
    }
}
