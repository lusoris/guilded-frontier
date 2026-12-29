# Guilded Frontier

An open-source 3D MMORPG in development where miners, merchants and adventurers share the fortunes of a high-fantasy gold rush.

[![Build status](https://img.shields.io/github/actions/workflow/status/lusoris/guilded-frontier/ci.yml?label=Build&labelColor=1B1F26&color=1FC6D8)](https://github.com/lusoris/guilded-frontier/actions)
[![Rust workspace](https://img.shields.io/badge/Server-Rust-C89B53?labelColor=1B1F26)](Cargo.toml)
[![Code license EUPL-1.2](https://img.shields.io/badge/Code-EUPL--1.2-E8B44C?labelColor=1B1F26)](LICENSE)

![Guilded Frontier concept art showing the First Waystone Spire above Charter Landing](docs/art/banner.jpg)

[**Explore the Sunreach**](https://lusoris.github.io/guilded-frontier/) · [Play locally](#play-locally) · [Roadmap](docs/ROADMAP.md) · [Contribute](CONTRIBUTING.md) · [Join the tavern](https://github.com/lusoris/guilded-frontier/discussions)

## What happens when the mine runs dry?

A scout finds fresh Aether across the ridge. A broker bids for the mining deed. A guild hires an escort because a waystone can carry a traveler home, but it shatters raw crystal. By nightfall the inn is full of people with a stake in tomorrow’s caravan.

That’s the world we’re building. [Meet the seven playstyles](docs/ROADMAP.md#seven-ways-to-play) and see how a crafter’s mark connects a forge in Charter Landing to a fight in the Sunken Kiln.

**Playable today** · A local Rust simulation with a terminal client and bots. The native 3D client is in development. All illustrations are concept art.

The game runs without generative AI. The [concept illustrations](docs/art/README.md) are temporary references. We welcome human-made art and audio with documented rights for the game.

## Play locally

Sunspire Frontier Valley is the first test region. This build lets you join the Rust simulation from a terminal.

Install [Rust with rustup](https://rustup.rs/). From the repository root, start a temporary world on your computer.

```sh
cargo run --locked -p gf-server
```

### Sell your first mining deed

Leave the server running. In two more terminals, start a seller and a buyer from the same folder. Run one command in each.

```sh
cargo run --locked -p client-tui -- --name Kestrel
```

```sh
cargo run --locked -p client-tui -- --name Rowan
```

**Kestrel** · Stay at the pier. Enter these commands one at a time. Keep the UUID from the first notice. The tonic has a different UUID and bears your maker’s mark.

```text
prospect pier
harvest pier
craft recipe_ley_tonic_t1
rest
```

1. **Kestrel** · Enter `auction DEED_UUID 100`, replacing `DEED_UUID` with the UUID from the Prospector Deed notice.
2. **Rowan** · When both windows show the open lot, enter `bid 1 120`. Replace `1` with the number after `Auction #` if it differs.
3. **Kestrel** · Wait for `high_bid=120`. Enter `gavel 1` three times with that same lot number. Both players see the lot go from `GoingOnce` to `GoingTwice` to `Settled`.

The pier has a finite supply and one deed. If someone already claimed it, join the bidding or restart the local server for a fresh world. Use `help` for commands and `quit` to disconnect. Ctrl+C stops the server and clears all characters and items.

To add four moving players for roughly a minute, run this in another terminal.

```sh
cargo run --locked -p gf-bots -- --count 4 --ticks 1200
```

## How it works

The Rust server advances the world 20 times per second. Clients send actions and receive nearby players and auctions five times per second. [World data](data/world/frontier_valley.ron) defines Charter Landing, the Sunspire dig camp and the veins. The [simulation](crates/gf-sim/src/lib.rs) handles combat, harvesting, crafting and auction settlement.

The server listens on loopback. Keep it local. It has no account authentication or durable saves. No database or AI service is needed to play.

## Verify the build

With Python 3 installed, run the workspace tests and a two-player trade followed by a four-bot session.

```sh
cargo test --locked --workspace
cargo build --locked --workspace
python3 tools/smoke.py
```

**Guilded Frontier** (GIL-did fron-TEER) takes its name from the guilds building towns at the edge of the gold rush.

[Code license](LICENSE) · [Concept art credits and terms](docs/art/README.md)
