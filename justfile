set shell := ["bash", "-euo", "pipefail", "-c"]

# List available recipes
default:
    @just --list

# Boot homelab/local observability + SpacetimeDB stack
up:
    docker compose -f infra/docker-compose.yml up -d

# Boot stack with PostgreSQL + Redis enabled for Spike A comparison
up-ecs:
    docker compose -f infra/docker-compose.yml --profile ecs up -d

# Stop local stack (preserves volumes)
down:
    docker compose -f infra/docker-compose.yml --profile ecs down

# Stop and wipe local dev volumes
nuke-volumes:
    docker compose -f infra/docker-compose.yml --profile ecs down -v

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
