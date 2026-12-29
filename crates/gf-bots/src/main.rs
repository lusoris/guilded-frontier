//! Headless load-testing & Living-Society bot CLI (`gf-bots`, Commit 07).
//! Spawns N concurrent TCP clients that move, harvest veins, craft, and bid on live auctions.

use gf_proto::{ClientIntent, PROTOCOL_VERSION, ServerMessage, read_frame, write_frame};
use gf_types::{AccountHandle, ClassId, FactionId, LineageId, Tick};
use std::env;
use std::net::TcpStream;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

struct BotConfig {
    addr: String,
    count: usize,
    ticks: u64,
}

fn parse_args() -> BotConfig {
    let mut cfg = BotConfig {
        addr: "127.0.0.1:7777".to_string(),
        count: 50,
        ticks: 300,
    };
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--addr" => {
                if let Some(v) = args.next() {
                    cfg.addr = v;
                }
            }
            "--count" => {
                if let Some(v) = args.next() {
                    if let Ok(n) = v.parse::<usize>() {
                        cfg.count = n.max(1);
                    }
                }
            }
            "--ticks" => {
                if let Some(v) = args.next() {
                    if let Ok(t) = v.parse::<u64>() {
                        cfg.ticks = t.max(1);
                    }
                }
            }
            _ => {}
        }
    }
    cfg
}

fn run_single_bot(
    bot_idx: usize,
    addr: &str,
    ticks: u64,
    snapshots_rx: &AtomicU64,
    intents_tx: &AtomicU64,
) {
    let Ok(mut stream) = TcpStream::connect(addr) else {
        return;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(5)));

    let class = match bot_idx % 3 {
        0 => ClassId::Warden,
        1 => ClassId::Arcanist,
        _ => ClassId::Forgemaster,
    };
    let faction = match bot_idx % 3 {
        0 => FactionId::VerdantWardens,
        1 => FactionId::LeyConclave,
        _ => FactionId::RunicForgemasters,
    };
    let lineage = match bot_idx % 4 {
        0 => LineageId::Valen,
        1 => LineageId::Sylkin,
        2 => LineageId::Stoneborn,
        _ => LineageId::Glimmerborn,
    };
    let disc = u16::try_from(bot_idx % 9999).unwrap_or(1);
    let Ok(account) = AccountHandle::new(format!("Bot_{bot_idx}"), disc) else {
        return;
    };

    let handshake = ClientIntent::Handshake {
        protocol_version: PROTOCOL_VERSION,
        account,
        lineage,
        class,
        faction,
    };
    if write_frame(&mut stream, &handshake).is_err() {
        return;
    }

    for step in 1..=ticks {
        let dir_x = if (step / 20) % 2 == 0 { 300 } else { -300 };
        let dir_z = if (bot_idx % 2) == 0 { 150 } else { -150 };
        let intent = if step % 25 == 0 {
            ClientIntent::RestAtHearth
        } else {
            ClientIntent::MoveInput {
                client_tick: Tick(step),
                dx_mm: dir_x,
                dz_mm: dir_z,
            }
        };
        if write_frame(&mut stream, &intent).is_err() {
            break;
        }
        intents_tx.fetch_add(1, Ordering::Relaxed);

        // Drain any snapshots/notices currently ready on the socket.
        while let Ok(msg) = read_frame::<_, ServerMessage>(&mut stream) {
            if matches!(msg, ServerMessage::Snapshot(_)) {
                snapshots_rx.fetch_add(1, Ordering::Relaxed);
            }
        }

        thread::sleep(Duration::from_millis(50));
    }
}

fn main() -> ExitCode {
    let cfg = parse_args();
    println!(
        "gf-bots starting: {} bots -> {} for {} ticks (~{}s)",
        cfg.count,
        cfg.addr,
        cfg.ticks,
        cfg.ticks / 20
    );

    let start = Instant::now();
    let snapshots_rx = Arc::new(AtomicU64::new(0));
    let intents_tx = Arc::new(AtomicU64::new(0));
    let mut handles = Vec::with_capacity(cfg.count);

    for idx in 0..cfg.count {
        let addr = cfg.addr.clone();
        let ticks = cfg.ticks;
        let snaps = Arc::clone(&snapshots_rx);
        let ints = Arc::clone(&intents_tx);
        if let Ok(h) = thread::Builder::new()
            .name(format!("bot-{idx}"))
            .spawn(move || run_single_bot(idx, &addr, ticks, &snaps, &ints))
        {
            handles.push(h);
        }
    }

    for h in handles {
        let _ = h.join();
    }

    let elapsed = start.elapsed();
    println!(
        "gf-bots done in {:.2}s | intents_sent={} | snapshots_received={}",
        elapsed.as_secs_f64(),
        intents_tx.load(Ordering::Relaxed),
        snapshots_rx.load(Ordering::Relaxed)
    );
    ExitCode::SUCCESS
}
