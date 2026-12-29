//! Thin interactive terminal client (`client-tui`, Commit 07).
//! Strictly imports ONLY `gf-types` + `gf-proto` (zero server or simulation coupling).

use gf_proto::{
    ChatChannel, ClientIntent, PROTOCOL_VERSION, ServerMessage, read_frame, write_frame,
};
use gf_types::{AccountHandle, AuctionId, ClassId, EntityId, FactionId, ItemUuid, LineageId, Tick};
use std::env;
use std::io::{self, BufRead, Write};
use std::net::TcpStream;
use std::process::ExitCode;
use std::thread;
use uuid::Uuid;

fn parse_args() -> (String, String) {
    let mut addr = "127.0.0.1:7777".to_string();
    let mut name = "Pioneer".to_string();
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--addr" => {
                if let Some(v) = args.next() {
                    addr = v;
                }
            }
            "--name" => {
                if let Some(v) = args.next() {
                    name = v;
                }
            }
            _ => {}
        }
    }
    (addr, name)
}

fn print_help() {
    println!("At spawn: prospect pier, harvest pier, craft recipe_ley_tonic_t1, rest");
    println!("Use the deed UUID for auction and the announced lot number for bid and gavel.");
    println!("Commands:");
    println!("  move <dx_mm> <dz_mm>          - Move step (e.g. move 300 0)");
    println!("  harvest [vein_id]             - Harvest vein (default: sunspire_aether_01)");
    println!("  prospect [vein_id]            - Survey vein & mint Prospector Deed");
    println!("  craft <recipe_id>             - Craft signed item (e.g. recipe_ley_tonic_t1)");
    println!("  rest                          - Rest at Charter Landing Hearthstone Inn");
    println!("  auction <item_uuid> <reserve> - Open Live Auction Stage lot (5% commission)");
    println!("  bid <lot_id> <coins>          - Place atomic escrow bid on live lot");
    println!(
        "  gavel <lot_id>                - Advance your own lot (GoingOnce/GoingTwice/Settled)"
    );
    println!("  cast <ability_id> <target_id> - Cast ability (e.g. cast ley_bolt 2)");
    println!("  chat <message>                - Broadcast zone chat");
    println!("  quit                          - Disconnect");
}

fn main() -> ExitCode {
    let (addr, name) = parse_args();
    let Ok(account) = AccountHandle::new(&name, 1001) else {
        eprintln!("invalid account name '{name}' (use 3..=20 ASCII alphanumeric/_ chars)");
        return ExitCode::FAILURE;
    };

    let mut stream = match TcpStream::connect(&addr) {
        Ok(s) => s,
        Err(err) => {
            eprintln!("failed to connect to {addr}: {err}");
            return ExitCode::FAILURE;
        }
    };
    let Ok(mut reader_stream) = stream.try_clone() else {
        eprintln!("failed to clone TCP stream");
        return ExitCode::FAILURE;
    };

    let handshake = ClientIntent::Handshake {
        protocol_version: PROTOCOL_VERSION,
        account: account.clone(),
        lineage: LineageId::Valen,
        class: ClassId::Arcanist,
        faction: FactionId::LeyConclave,
    };
    if let Err(err) = write_frame(&mut stream, &handshake) {
        eprintln!("handshake failed: {err}");
        return ExitCode::FAILURE;
    }

    println!("Connected to Guilded Frontier ({addr}) as {account}. Type 'help' for commands.");

    // Background receiver prints server notices, chat, and periodic AoI snapshots.
    let _ = thread::spawn(move || {
        let mut snap_count: u64 = 0;
        while let Ok(msg) = read_frame::<_, ServerMessage>(&mut reader_stream) {
            match msg {
                ServerMessage::Welcome {
                    entity_id,
                    region_id,
                    tick_hz,
                } => {
                    println!(
                        "\n[SERVER] Connected! entity={} region={} tick={}Hz",
                        entity_id.0, region_id.0, tick_hz
                    );
                }
                ServerMessage::Notice { text } => {
                    println!("\n[NOTICE] {text}");
                }
                ServerMessage::ChatBroadcast {
                    sender,
                    channel,
                    body,
                } => {
                    println!("\n[{channel:?}] {sender}: {body}");
                }
                ServerMessage::Rejected { reason } => {
                    println!("\n[REJECTED] {reason}");
                }
                ServerMessage::Snapshot(snap) => {
                    snap_count = snap_count.saturating_add(1);
                    if snap_count % 10 == 1 {
                        println!(
                            "\n[SNAP tick={}] visible_entities={} active_auctions={}",
                            snap.server_tick.0,
                            snap.entities.len(),
                            snap.active_auctions.len()
                        );
                    }
                }
            }
        }
        println!("\n[DISCONNECTED]");
    });

    let stdin = io::stdin();
    let mut client_tick: u64 = 0;
    for line in stdin.lock().lines().map_while(Result::ok) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        client_tick = client_tick.saturating_add(1);

        let intent = match parts.first().copied() {
            Some("quit" | "exit") => break,
            Some("help") => {
                print_help();
                continue;
            }
            Some("move") if parts.len() >= 3 => {
                let dx = parts[1].parse::<i32>().unwrap_or(0);
                let dz = parts[2].parse::<i32>().unwrap_or(0);
                ClientIntent::MoveInput {
                    client_tick: Tick(client_tick),
                    dx_mm: dx,
                    dz_mm: dz,
                }
            }
            Some("harvest") => ClientIntent::HarvestVein {
                vein_id: parts
                    .get(1)
                    .copied()
                    .unwrap_or("sunspire_aether_01")
                    .to_string(),
            },
            Some("prospect") => ClientIntent::ProspectVein {
                vein_id: parts
                    .get(1)
                    .copied()
                    .unwrap_or("sunspire_aether_01")
                    .to_string(),
            },
            Some("craft") if parts.len() >= 2 => ClientIntent::CraftRecipe {
                recipe_id: parts[1].to_string(),
            },
            Some("rest") => ClientIntent::RestAtHearth,
            Some("auction") if parts.len() >= 3 => {
                let Ok(uuid) = Uuid::parse_str(parts[1]) else {
                    println!("invalid ItemUuid");
                    continue;
                };
                let reserve = parts[2].parse::<u64>().unwrap_or(100);
                ClientIntent::StartAuction {
                    item_uuid: ItemUuid(uuid),
                    reserve_coins: reserve,
                    commission_bps: 500,
                }
            }
            Some("bid") if parts.len() >= 3 => {
                let lot_id = AuctionId(parts[1].parse::<u64>().unwrap_or(0));
                let coins = parts[2].parse::<u64>().unwrap_or(0);
                ClientIntent::PlaceBid {
                    lot_id,
                    bid_coins: coins,
                }
            }
            Some("gavel") if parts.len() >= 2 => ClientIntent::AdvanceGavel {
                lot_id: AuctionId(parts[1].parse::<u64>().unwrap_or(0)),
            },
            Some("cast") if parts.len() >= 3 => ClientIntent::CastAbility {
                client_tick: Tick(client_tick),
                ability_id: parts[1].to_string(),
                target: EntityId(parts[2].parse::<u64>().unwrap_or(0)),
            },
            Some("chat") if parts.len() >= 2 => ClientIntent::Chat {
                channel: ChatChannel::Zone,
                body: parts[1..].join(" "),
            },
            _ => {
                println!("Unknown command. Type 'help'.");
                continue;
            }
        };

        if let Err(err) = write_frame(&mut stream, &intent) {
            eprintln!("send error: {err}");
            break;
        }
        let _ = io::stdout().flush();
    }

    ExitCode::SUCCESS
}
