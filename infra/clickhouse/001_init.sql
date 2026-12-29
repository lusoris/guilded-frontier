CREATE DATABASE IF NOT EXISTS gf_telemetry;

CREATE TABLE IF NOT EXISTS gf_telemetry.sim_tick_metrics (
    ts DateTime64(3) DEFAULT now64(3),
    region_id UInt32,
    tick UInt64,
    entity_count UInt32,
    tick_duration_us UInt32,
    avg_client_bytes_per_sec UInt32
)
ENGINE = MergeTree
PARTITION BY toYYYYMM(ts)
ORDER BY (region_id, ts);

CREATE TABLE IF NOT EXISTS gf_telemetry.economy_ledger (
    ts DateTime64(3) DEFAULT now64(3),
    region_id UInt32,
    tick UInt64,
    event_type LowCardinality(String),
    item_uuid String,
    item_def_id LowCardinality(String),
    quantity Int64,
    coin_delta Int64,
    reason LowCardinality(String)
)
ENGINE = MergeTree
PARTITION BY toYYYYMM(ts)
ORDER BY (region_id, event_type, ts);

CREATE MATERIALIZED VIEW IF NOT EXISTS gf_telemetry.mv_daily_economy_flow
ENGINE = SummingMergeTree
ORDER BY (day, region_id, event_type)
AS
SELECT
    toDate(ts) AS day,
    region_id,
    event_type,
    sum(coin_delta) AS total_coin_delta,
    sum(quantity) AS total_item_qty,
    count() AS tx_count
FROM gf_telemetry.economy_ledger
GROUP BY day, region_id, event_type;
