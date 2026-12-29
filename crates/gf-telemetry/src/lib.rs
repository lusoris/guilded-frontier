//! Non-blocking background telemetry emitter streaming `sim_tick_metrics` and
//! `economy_ledger` batches directly into `ClickHouse` over HTTP (`JSONEachRow`).

use gf_sim::inventory::LedgerEvent;
use gf_types::{RegionId, Tick};
use serde::Serialize;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::mpsc::{self, SyncSender};
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone, Serialize)]
struct TickMetricRow {
    region_id: u32,
    tick: u64,
    entity_count: u32,
    tick_duration_us: u32,
    avg_client_bytes_per_sec: u32,
}

#[derive(Debug, Clone, Serialize)]
struct EconomyLedgerRow {
    region_id: u32,
    tick: u64,
    event_type: String,
    item_uuid: String,
    item_def_id: String,
    quantity: i64,
    coin_delta: i64,
    reason: String,
}

#[derive(Debug)]
enum TelemetryMsg {
    Tick(TickMetricRow),
    Economy(EconomyLedgerRow),
}

/// Handle to the background `ClickHouse` telemetry worker.
/// Never blocks the authoritative server tick loop—drops telemetry cleanly under backpressure.
#[derive(Debug, Clone)]
pub struct TelemetryClient {
    tx: Option<SyncSender<TelemetryMsg>>,
}

impl TelemetryClient {
    /// Starts a background emitter targeting `endpoint` (e.g., `http://127.0.0.1:8123`).
    pub fn start(endpoint: Option<String>, user: String, password: String) -> Self {
        let Some(raw_url) = endpoint else {
            return Self { tx: None };
        };
        let host_port = raw_url
            .trim_start_matches("http://")
            .trim_start_matches("https://")
            .trim_end_matches('/')
            .to_string();

        let (tx, rx) = mpsc::sync_channel::<TelemetryMsg>(4096);
        let _ = thread::Builder::new()
            .name("gf-telemetry-ch".to_string())
            .spawn(move || {
                let mut tick_batch: Vec<String> = Vec::with_capacity(64);
                let mut econ_batch: Vec<String> = Vec::with_capacity(64);

                loop {
                    match rx.recv_timeout(Duration::from_secs(2)) {
                        Ok(TelemetryMsg::Tick(row)) => {
                            if let Ok(line) = serde_json::to_string(&row) {
                                tick_batch.push(line);
                            }
                        }
                        Ok(TelemetryMsg::Economy(row)) => {
                            if let Ok(line) = serde_json::to_string(&row) {
                                econ_batch.push(line);
                            }
                        }
                        Err(mpsc::RecvTimeoutError::Timeout) => {}
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    }

                    if tick_batch.len() >= 20 {
                        flush_batch(
                            &host_port,
                            &user,
                            &password,
                            "gf_telemetry.sim_tick_metrics",
                            &mut tick_batch,
                        );
                    }
                    if econ_batch.len() >= 20 {
                        flush_batch(
                            &host_port,
                            &user,
                            &password,
                            "gf_telemetry.economy_ledger",
                            &mut econ_batch,
                        );
                    }
                }

                flush_batch(
                    &host_port,
                    &user,
                    &password,
                    "gf_telemetry.sim_tick_metrics",
                    &mut tick_batch,
                );
                flush_batch(
                    &host_port,
                    &user,
                    &password,
                    "gf_telemetry.economy_ledger",
                    &mut econ_batch,
                );
            });

        Self { tx: Some(tx) }
    }

    pub fn record_tick(
        &self,
        region_id: RegionId,
        tick: Tick,
        entity_count: usize,
        tick_duration_us: u32,
        avg_client_bytes_per_sec: u32,
    ) {
        let Some(tx) = &self.tx else {
            return;
        };
        let _ = tx.try_send(TelemetryMsg::Tick(TickMetricRow {
            region_id: region_id.0,
            tick: tick.0,
            entity_count: u32::try_from(entity_count).unwrap_or(u32::MAX),
            tick_duration_us,
            avg_client_bytes_per_sec,
        }));
    }

    pub fn record_ledger(&self, region_id: RegionId, event: &LedgerEvent) {
        let Some(tx) = &self.tx else {
            return;
        };
        let row = match event {
            LedgerEvent::Minted {
                tick,
                uuid,
                def_id,
                quantity,
                reason,
                ..
            } => EconomyLedgerRow {
                region_id: region_id.0,
                tick: tick.0,
                event_type: "minted".to_string(),
                item_uuid: uuid.to_string(),
                item_def_id: def_id.clone(),
                quantity: i64::from(*quantity),
                coin_delta: 0,
                reason: reason.clone(),
            },
            LedgerEvent::Transferred { tick, uuid, .. } => EconomyLedgerRow {
                region_id: region_id.0,
                tick: tick.0,
                event_type: "transferred".to_string(),
                item_uuid: uuid.to_string(),
                item_def_id: String::new(),
                quantity: 0,
                coin_delta: 0,
                reason: "atomic_transfer".to_string(),
            },
            LedgerEvent::Burned {
                tick, uuid, reason, ..
            } => EconomyLedgerRow {
                region_id: region_id.0,
                tick: tick.0,
                event_type: "burned".to_string(),
                item_uuid: uuid.to_string(),
                item_def_id: String::new(),
                quantity: -1,
                coin_delta: 0,
                reason: reason.clone(),
            },
            LedgerEvent::CoinFlow {
                tick,
                delta,
                reason,
                ..
            } => EconomyLedgerRow {
                region_id: region_id.0,
                tick: tick.0,
                event_type: if *delta >= 0 {
                    "coin_faucet".to_string()
                } else {
                    "coin_sink".to_string()
                },
                item_uuid: String::new(),
                item_def_id: "coin".to_string(),
                quantity: 0,
                coin_delta: *delta,
                reason: reason.clone(),
            },
        };
        let _ = tx.try_send(TelemetryMsg::Economy(row));
    }
}

fn flush_batch(host_port: &str, user: &str, password: &str, table: &str, batch: &mut Vec<String>) {
    if batch.is_empty() {
        return;
    }
    let body = batch.join("\n");
    batch.clear();

    let Ok(mut stream) = TcpStream::connect(host_port) else {
        return;
    };
    let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));
    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));

    let query = format!("INSERT%20INTO%20{table}%20FORMAT%20JSONEachRow");
    let req = format!(
        "POST /?query={query} HTTP/1.1\r\nHost: {host_port}\r\nX-ClickHouse-User: {user}\r\nX-ClickHouse-Key: {password}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    if stream.write_all(req.as_bytes()).is_ok() {
        let mut discard = [0u8; 256];
        let _ = stream.read(&mut discard);
    }
}
