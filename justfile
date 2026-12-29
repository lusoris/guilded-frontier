set shell := ["bash", "-euo", "pipefail", "-c"]

# List available recipes
default:
    @just --list

# Start only the SpacetimeDB comparison and shared telemetry
up:
    python3 tools/check_stacks.py --before-start docker-compose.yml
    docker compose -f infra/docker-compose.yml up -d

# Start only the ECS dependencies and shared telemetry
up-ecs:
    python3 tools/check_stacks.py --before-start docker-compose.ecs.yml
    docker compose -f infra/docker-compose.ecs.yml up -d

# Stop SpacetimeDB and telemetry, preserving data
down:
    docker compose -f infra/docker-compose.yml down

down-ecs:
    docker compose -f infra/docker-compose.ecs.yml down

# Wipe volumes for the selected comparison, including shared telemetry
nuke-volumes:
    docker compose -f infra/docker-compose.yml down -v

nuke-volumes-ecs:
    docker compose -f infra/docker-compose.ecs.yml down -v

# Run full local quality gate (format, clippy, schema-check, determinism tests)
check: fmt-check lint schema test

fmt:
    cargo fmt --all

fmt-check:
    cargo fmt --all -- --check

lint:
    cargo clippy --workspace --all-targets -- -D warnings

schema:
    cargo run --package schema-check -- --data-dir data

test:
    cargo test --workspace

deny:
    cargo deny check

# Run authoritative 20 Hz zone server without external services
dev-server:
    cargo run --package gf-server -- --bind 127.0.0.1:7777 --data-dir data --clickhouse none

# Launch interactive terminal client (thin presentation shell)
dev-tui name="Pioneer":
    cargo run --package client-tui -- --addr 127.0.0.1:7777 --name {{name}}

# Spawn headless load & Living-Society bots against the running server
bots count="50" ticks="300":
    cargo run --release --package gf-bots -- --addr 127.0.0.1:7777 --count {{count}} --ticks {{ticks}}

# Run deterministic simulation throughput tests in release mode
sim-bench:
    cargo test --release --package gf-sim -- --nocapture

clean:
    cargo clean
