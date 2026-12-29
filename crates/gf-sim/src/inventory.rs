//! Anti-duping item ledger enforcing a strict single-owner invariant on immutable `ItemUuid`s,
//! atomic auction escrow locking, and permanent signed Crafter Marks.

use gf_types::{AccountHandle, EntityId, ItemUuid, Tick};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemInstance {
    pub uuid: ItemUuid,
    pub def_id: String,
    pub owner: EntityId,
    pub durability: u32,
    pub quantity: u32,
    /// Permanent signature stamped on player-crafted items or discovered deeds.
    pub crafter_mark: Option<AccountHandle>,
    /// True while locked in an active `AuctionLot` or `LocalMarket` escrow.
    pub escrowed: bool,
}

/// Immutable economic audit event streamed to `ClickHouse` for anti-dupe & MER tracking.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum LedgerEvent {
    Minted {
        tick: Tick,
        uuid: ItemUuid,
        def_id: String,
        owner: EntityId,
        quantity: u32,
        reason: String,
    },
    Transferred {
        tick: Tick,
        uuid: ItemUuid,
        from: EntityId,
        to: EntityId,
    },
    Burned {
        tick: Tick,
        uuid: ItemUuid,
        owner: EntityId,
        reason: String,
    },
    CoinFlow {
        tick: Tick,
        actor: EntityId,
        delta: i64,
        reason: String,
    },
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum InventoryError {
    #[error("duplicate item UUID detected: {0:?}")]
    DuplicateUuid(ItemUuid),
    #[error("item {0:?} not found")]
    NotFound(ItemUuid),
    #[error("entity {actor:?} does not own item {uuid:?}")]
    NotOwner { actor: EntityId, uuid: ItemUuid },
    #[error("item {0:?} is currently locked in escrow")]
    LockedInEscrow(ItemUuid),
    #[error("cannot transfer item to the same owner")]
    SelfTransfer,
}

#[derive(Debug, Default, Clone)]
pub struct ItemLedger {
    items: BTreeMap<ItemUuid, ItemInstance>,
}

impl ItemLedger {
    pub fn mint(
        &mut self,
        tick: Tick,
        instance: ItemInstance,
        reason: impl Into<String>,
    ) -> Result<LedgerEvent, InventoryError> {
        if self.items.contains_key(&instance.uuid) {
            return Err(InventoryError::DuplicateUuid(instance.uuid));
        }
        let event = LedgerEvent::Minted {
            tick,
            uuid: instance.uuid,
            def_id: instance.def_id.clone(),
            owner: instance.owner,
            quantity: instance.quantity,
            reason: reason.into(),
        };
        self.items.insert(instance.uuid, instance);
        Ok(event)
    }

    pub fn lock_escrow(
        &mut self,
        uuid: ItemUuid,
        owner: EntityId,
    ) -> Result<&ItemInstance, InventoryError> {
        let item = self
            .items
            .get_mut(&uuid)
            .ok_or(InventoryError::NotFound(uuid))?;
        if item.owner != owner {
            return Err(InventoryError::NotOwner { actor: owner, uuid });
        }
        if item.escrowed {
            return Err(InventoryError::LockedInEscrow(uuid));
        }
        item.escrowed = true;
        Ok(item)
    }

    pub fn release_escrow(&mut self, uuid: ItemUuid) -> Result<(), InventoryError> {
        let item = self
            .items
            .get_mut(&uuid)
            .ok_or(InventoryError::NotFound(uuid))?;
        item.escrowed = false;
        Ok(())
    }

    /// Settles an escrowed auction/market transfer atomically.
    pub fn settle_escrow_transfer(
        &mut self,
        tick: Tick,
        uuid: ItemUuid,
        expected_seller: EntityId,
        buyer: EntityId,
    ) -> Result<LedgerEvent, InventoryError> {
        let item = self
            .items
            .get_mut(&uuid)
            .ok_or(InventoryError::NotFound(uuid))?;
        if item.owner != expected_seller {
            return Err(InventoryError::NotOwner {
                actor: expected_seller,
                uuid,
            });
        }
        item.owner = buyer;
        item.escrowed = false;
        Ok(LedgerEvent::Transferred {
            tick,
            uuid,
            from: expected_seller,
            to: buyer,
        })
    }

    /// Atomic single-owner transfer. Fails cleanly if the item is escrowed or no longer owned.
    pub fn transfer_atomic(
        &mut self,
        tick: Tick,
        uuid: ItemUuid,
        from: EntityId,
        to: EntityId,
    ) -> Result<LedgerEvent, InventoryError> {
        if from == to {
            return Err(InventoryError::SelfTransfer);
        }
        let item = self
            .items
            .get_mut(&uuid)
            .ok_or(InventoryError::NotFound(uuid))?;
        if item.owner != from {
            return Err(InventoryError::NotOwner { actor: from, uuid });
        }
        if item.escrowed {
            return Err(InventoryError::LockedInEscrow(uuid));
        }
        item.owner = to;
        Ok(LedgerEvent::Transferred {
            tick,
            uuid,
            from,
            to,
        })
    }

    /// Consumes `qty` units of `def_id` owned (and unescrowed) by `owner` for crafting.
    pub fn consume_materials(
        &mut self,
        tick: Tick,
        owner: EntityId,
        def_id: &str,
        required_qty: u32,
        reason: &str,
    ) -> Option<Vec<LedgerEvent>> {
        let candidates: Vec<(ItemUuid, u32)> = self
            .items
            .values()
            .filter(|i| i.owner == owner && !i.escrowed && i.def_id == def_id)
            .map(|i| (i.uuid, i.quantity))
            .collect();

        let total_avail: u32 = candidates.iter().map(|(_, q)| *q).sum();
        if total_avail < required_qty {
            return None;
        }

        let mut remaining = required_qty;
        let mut events = Vec::new();
        for (uuid, qty) in candidates {
            if remaining == 0 {
                break;
            }
            if qty <= remaining {
                remaining -= qty;
                self.items.remove(&uuid);
                events.push(LedgerEvent::Burned {
                    tick,
                    uuid,
                    owner,
                    reason: reason.to_string(),
                });
            } else if let Some(item) = self.items.get_mut(&uuid) {
                item.quantity -= remaining;
                remaining = 0;
            }
        }
        Some(events)
    }

    pub fn get(&self, uuid: &ItemUuid) -> Option<&ItemInstance> {
        self.items.get(uuid)
    }

    pub fn owned_by(&self, owner: EntityId) -> Vec<&ItemInstance> {
        self.items.values().filter(|i| i.owner == owner).collect()
    }

    pub fn total_items(&self) -> usize {
        self.items.len()
    }
}
