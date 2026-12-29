//! Authoritative 20 Hz zone server for Guilded Frontier (Walking Skeleton — Commit 06).
//!
//! Runs `SimWorld` deterministically on a fixed 50 ms tick loop, broadcasts AoI-filtered
//! `WorldSnapshotDelta` frames to connected clients, and streams real tick & economy
//! telemetry into `ClickHouse` for live Grafana dashboards.

use gf_data::GameData;
use gf_proto::{
    AuctionSummary, ChatChannel, ClientIntent, DEFAULT_AOI_RADIUS_MM, EntitySnapshot,
    PROTOCOL_VERSION, ServerMessage, WorldSnapshotDelta, filter_aoi, read_frame, write_frame,
};
use gf_sim::{SimCommand, SimEvent, SimWorld};
use gf_telemetry::TelemetryClient;
use gf_types::{AccountHandle, ClassId, EntityId, FactionId, LineageId, Pos3, RegionId};
use std::collections::BTreeMap;
use std::env;
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

const TICK_HZ: u16 = 20;
const TICK_DURATION: Duration = Duration::from_millis(50);

enum InboundEvent {
    ClientJoined {
        entity_id: EntityId,
        account: AccountHandle,
        lineage: LineageId,
        class: ClassId,
        faction: FactionId,
        outbound: Sender<ServerMessage>,
    },
    Intent {
        entity_id: EntityId,
        intent: ClientIntent,
    },
    ClientLeft {
        entity_id: EntityId,
    },
}

struct ServerConfig {
    bind_addr: String,
    data_dir: PathBuf,
    clickhouse_url: Option<String>,
}

fn parse_args() -> ServerConfig {
    let mut cfg = ServerConfig {
        bind_addr: "127.0.0.1:7777".to_string(),
        data_dir: PathBuf::from("data"),
        clickhouse_url: None,
    };
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--bind" => {
                if let Some(v) = args.next() {
                    cfg.bind_addr = v;
                }
            }
            "--data-dir" => {
                if let Some(v) = args.next() {
                    cfg.data_dir = PathBuf::from(v);
                }
            }
            "--clickhouse" => {
                if let Some(v) = args.next() {
                    cfg.clickhouse_url = if v == "none" { None } else { Some(v) };
                }
            }
            _ => {}
        }
    }
    cfg
}

fn spawn_client_io(stream: TcpStream, entity_id: EntityId, inbound_tx: Sender<InboundEvent>) {
    let Ok(mut reader_stream) = stream.try_clone() else {
        return;
    };
    let mut writer_stream = stream;

    let _ = thread::spawn(move || {
        // Require protocol handshake as the very first frame.
        let Ok(first_intent) = read_frame::<_, ClientIntent>(&mut reader_stream) else {
            return;
        };
        let ClientIntent::Handshake {
            protocol_version,
            account,
            lineage,
            class,
            faction,
        } = first_intent
        else {
            let _ = write_frame(
                &mut writer_stream,
                &ServerMessage::Rejected {
                    reason: "first packet must be Handshake".to_string(),
                },
            );
            return;
        };

        if protocol_version != PROTOCOL_VERSION {
            let _ = write_frame(
                &mut writer_stream,
                &ServerMessage::Rejected {
                    reason: format!(
                        "protocol mismatch: server={PROTOCOL_VERSION}, client={protocol_version}"
                    ),
                },
            );
            return;
        }

        let (out_tx, out_rx) = mpsc::channel::<ServerMessage>();
        if inbound_tx
            .send(InboundEvent::ClientJoined {
                entity_id,
                account,
                lineage,
                class,
                faction,
                outbound: out_tx,
            })
            .is_err()
        {
            return;
        }

        // Dedicated writer thread prevents slow clients from stalling the 20 Hz simulation loop.
        let _ = thread::spawn(move || {
            while let Ok(msg) = out_rx.recv() {
                if write_frame(&mut writer_stream, &msg).is_err() {
                    break;
                }
            }
        });

        while let Ok(intent) = read_frame::<_, ClientIntent>(&mut reader_stream) {
            if inbound_tx
                .send(InboundEvent::Intent { entity_id, intent })
                .is_err()
            {
                break;
            }
        }
        let _ = inbound_tx.send(InboundEvent::ClientLeft { entity_id });
    });
}

fn run_simulation_loop(
    data: &GameData,
    inbound_rx: &Receiver<InboundEvent>,
    telemetry: &TelemetryClient,
) -> Result<(), String> {
    let region_id = RegionId(1);
    let mut world = SimWorld::new(region_id, 0x6F1D_0001, data).map_err(|e| e.to_string())?;
    let mut sessions: BTreeMap<EntityId, Sender<ServerMessage>> = BTreeMap::new();
    let mut chat_queue: Vec<(EntityId, ChatChannel, String)> = Vec::new();
    let mut sim_commands: Vec<SimCommand> = Vec::new();

    println!(
        "gf-server simulation online: region={} ({} veins), tick={} Hz",
        region_id.0,
        world.veins.len(),
        TICK_HZ
    );

    loop {
        let tick_start = Instant::now();
        sim_commands.clear();
        chat_queue.clear();

        // Drain all inbound network messages queued since the previous tick.
        while let Ok(ev) = inbound_rx.try_recv() {
            match ev {
                InboundEvent::ClientJoined {
                    entity_id,
                    account,
                    lineage,
                    class,
                    faction,
                    outbound,
                } => {
                    // Spawn at Charter Landing Safe Hub (0, 0, 0).
                    if world
                        .spawn_actor(
                            entity_id,
                            account.clone(),
                            (lineage, class, faction),
                            Pos3::ZERO,
                            data,
                        )
                        .is_ok()
                    {
                        let _ = outbound.send(ServerMessage::Welcome {
                            entity_id,
                            region_id,
                            tick_hz: TICK_HZ,
                        });
                        let _ = outbound.send(ServerMessage::Notice {
                            text: format!(
                                "Welcome to Charter Landing, {account}. EntityId={}",
                                entity_id.0
                            ),
                        });
                        sessions.insert(entity_id, outbound);
                    }
                }
                InboundEvent::ClientLeft { entity_id } => {
                    sessions.remove(&entity_id);
                    world.actors.remove(&entity_id);
                }
                InboundEvent::Intent { entity_id, intent } => match intent {
                    ClientIntent::Handshake { .. } => {}
                    ClientIntent::MoveInput { dx_mm, dz_mm, .. } => {
                        sim_commands.push(SimCommand::Move {
                            actor: entity_id,
                            dx_mm: i64::from(dx_mm),
                            dz_mm: i64::from(dz_mm),
                        });
                    }
                    ClientIntent::CastAbility {
                        ability_id, target, ..
                    } => {
                        sim_commands.push(SimCommand::UseAbility {
                            actor: entity_id,
                            target,
                            ability_id,
                        });
                    }
                    ClientIntent::HarvestVein { vein_id } => {
                        sim_commands.push(SimCommand::HarvestVein {
                            actor: entity_id,
                            vein_id,
                        });
                    }
                    ClientIntent::ProspectVein { vein_id } => {
                        sim_commands.push(SimCommand::ProspectVein {
                            actor: entity_id,
                            vein_id,
                        });
                    }
                    ClientIntent::CraftRecipe { recipe_id } => {
                        sim_commands.push(SimCommand::CraftRecipe {
                            actor: entity_id,
                            recipe_id,
                        });
                    }
                    ClientIntent::RestAtHearth => {
                        sim_commands.push(SimCommand::RestAtHearth { actor: entity_id });
                    }
                    ClientIntent::RequestTrade { to, item_uuid } => {
                        sim_commands.push(SimCommand::TransferItem {
                            from: entity_id,
                            to,
                            item_uuid,
                        });
                    }
                    ClientIntent::StartAuction {
                        item_uuid,
                        reserve_coins,
                        commission_bps,
                    } => {
                        // In walking skeleton, the initiating pioneer acts as both seller & chartered Auctioneer.
                        sim_commands.push(SimCommand::StartAuction {
                            seller: entity_id,
                            auctioneer: entity_id,
                            item_uuid,
                            reserve_coins,
                            commission_bps,
                        });
                    }
                    ClientIntent::PlaceBid { lot_id, bid_coins } => {
                        sim_commands.push(SimCommand::PlaceBid {
                            bidder: entity_id,
                            lot_id,
                            bid_coins,
                        });
                    }
                    ClientIntent::AdvanceGavel { lot_id } => {
                        sim_commands.push(SimCommand::AdvanceAuctionGavel {
                            auctioneer: entity_id,
                            lot_id,
                        });
                    }
                    ClientIntent::Chat { channel, body } => {
                        chat_queue.push((entity_id, channel, body));
                    }
                },
            }
        }

        // Advance authoritative deterministic simulation by 1 tick.
        let events = world.step(&sim_commands, data);

        // Route simulation events to telemetry + relevant players.
        for ev in &events {
            match ev {
                SimEvent::Ledger(ledger_ev) => {
                    telemetry.record_ledger(region_id, ledger_ev);
                }
                SimEvent::VeinDeedMinted { actor, deed } => {
                    if let Some(tx) = sessions.get(actor) {
                        let _ = tx.send(ServerMessage::Notice {
                            text: format!(
                                "Prospector Deed minted for {}! UUID={}",
                                deed.vein_id, deed.deed_uuid
                            ),
                        });
                    }
                }
                SimEvent::ItemCrafted {
                    crafter,
                    recipe_id,
                    output_uuid,
                    crafter_mark,
                } => {
                    if let Some(tx) = sessions.get(crafter) {
                        let _ = tx.send(ServerMessage::Notice {
                            text: format!(
                                "Crafted {recipe_id} (UUID={output_uuid}, signed by {crafter_mark})"
                            ),
                        });
                    }
                }
                SimEvent::AuctionUpdated { lot } => {
                    let text = format!(
                        "[Auction #{}] {} | status={:?} | high_bid={} (reserve={})",
                        lot.lot_id.0,
                        lot.item_def_id,
                        lot.status,
                        lot.highest_bid,
                        lot.reserve_coins
                    );
                    for tx in sessions.values() {
                        let _ = tx.send(ServerMessage::Notice { text: text.clone() });
                    }
                }
                SimEvent::FatigueCleared { actor, .. } => {
                    if let Some(tx) = sessions.get(actor) {
                        let _ = tx.send(ServerMessage::Notice {
                            text: "Rested at The Hearthstone Inn: Ley-Fatigue cleared.".to_string(),
                        });
                    }
                }
                SimEvent::CommandRejected { actor, reason } => {
                    if let Some(tx) = sessions.get(actor) {
                        let _ = tx.send(ServerMessage::Rejected {
                            reason: reason.clone(),
                        });
                    }
                }
                SimEvent::VeinHarvested {
                    actor,
                    vein_id,
                    extracted_qty,
                    vein_status,
                    ..
                } => {
                    if let Some(tx) = sessions.get(actor) {
                        let _ = tx.send(ServerMessage::Notice {
                            text: format!(
                                "Harvested {extracted_qty} from {vein_id} ({vein_status:?})"
                            ),
                        });
                    }
                }
                SimEvent::ActorMoved { .. } | SimEvent::AbilityResolved { .. } => {}
            }
        }

        // Broadcast chat lines.
        for (sender_id, channel, body) in &chat_queue {
            let sender_name = world.actors.get(sender_id).map_or_else(
                || format!("Entity#{}", sender_id.0),
                |a| a.account.to_string(),
            );
            for tx in sessions.values() {
                let _ = tx.send(ServerMessage::ChatBroadcast {
                    sender: sender_name.clone(),
                    channel: *channel,
                    body: body.clone(),
                });
            }
        }

        // Broadcast AoI-filtered snapshots every 4 ticks (5 Hz snapshot cadence for skeleton).
        let mut approx_bytes_sent: usize = 0;
        if world.tick.0 % 4 == 0 && !sessions.is_empty() {
            let all_entities: Vec<EntitySnapshot> = world
                .actors
                .values()
                .map(|a| EntitySnapshot {
                    id: a.id,
                    handle: a.account.to_string(),
                    class: a.class,
                    faction: a.faction,
                    pos: a.pos,
                    hp: a.hp,
                    max_hp: a.max_hp,
                    coins: a.coins,
                    ley_fatigue: a.ley_fatigue,
                })
                .collect();

            let active_auctions: Vec<AuctionSummary> = world
                .exchange
                .active_lots()
                .into_iter()
                .map(|l| AuctionSummary {
                    lot_id: l.lot_id,
                    settlement_id: l.settlement_id,
                    item_def_id: l.item_def_id.clone(),
                    item_uuid: l.item_uuid,
                    seller: l.seller,
                    auctioneer: l.auctioneer,
                    highest_bid: l.highest_bid,
                    reserve_coins: l.reserve_coins,
                    status: format!("{:?}", l.status),
                })
                .collect();

            for (viewer_id, tx) in &sessions {
                let viewer_pos = world.actors.get(viewer_id).map_or(Pos3::ZERO, |a| a.pos);
                let visible: Vec<EntitySnapshot> =
                    filter_aoi(viewer_pos, DEFAULT_AOI_RADIUS_MM, &all_entities)
                        .into_iter()
                        .cloned()
                        .collect();
                approx_bytes_sent = approx_bytes_sent.saturating_add(visible.len() * 96);
                let _ = tx.send(ServerMessage::Snapshot(WorldSnapshotDelta {
                    server_tick: world.tick,
                    region_id,
                    entities: visible,
                    active_auctions: active_auctions.clone(),
                }));
            }
        }

        let elapsed = tick_start.elapsed();
        let tick_us = u32::try_from(elapsed.as_micros()).unwrap_or(u32::MAX);
        let avg_bps = if sessions.is_empty() {
            0
        } else {
            u32::try_from((approx_bytes_sent / sessions.len()).saturating_mul(usize::from(TICK_HZ)))
                .unwrap_or(u32::MAX)
        };
        telemetry.record_tick(region_id, world.tick, world.actors.len(), tick_us, avg_bps);

        if world.tick.0 % 200 == 0 {
            println!(
                "[tick={}] entities={} active_auctions={} ledger_items={} tick_us={}",
                world.tick.0,
                world.actors.len(),
                world.exchange.active_lots().len(),
                world.ledger.total_items(),
                tick_us
            );
        }

        if let Some(sleep_for) = TICK_DURATION.checked_sub(elapsed) {
            thread::sleep(sleep_for);
        }
    }
}

fn main() -> ExitCode {
    let cfg = parse_args();
    let data = match GameData::load_and_validate(&cfg.data_dir) {
        Ok(d) => d,
        Err(err) => {
            eprintln!("failed to load game data: {err}");
            return ExitCode::FAILURE;
        }
    };

    let listener = match TcpListener::bind(&cfg.bind_addr) {
        Ok(l) => l,
        Err(err) => {
            eprintln!("failed to bind {}: {err}", cfg.bind_addr);
            return ExitCode::FAILURE;
        }
    };
    println!("gf-server listening on {}", cfg.bind_addr);

    let telemetry = TelemetryClient::start(
        cfg.clickhouse_url,
        "gf".to_string(),
        env::var("GF_CLICKHOUSE_PASSWORD").unwrap_or_default(),
    );
    let (inbound_tx, inbound_rx) = mpsc::channel::<InboundEvent>();

    let accept_tx = inbound_tx;
    let _ = thread::spawn(move || {
        let mut next_entity: u64 = 1;
        for stream in listener.incoming().flatten() {
            let entity_id = EntityId(next_entity);
            next_entity = next_entity.saturating_add(1);
            spawn_client_io(stream, entity_id, accept_tx.clone());
        }
    });

    if let Err(err) = run_simulation_loop(&data, &inbound_rx, &telemetry) {
        eprintln!("server error: {err}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
