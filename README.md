# Guilded Frontier

A cross-platform 3D MMORPG in development where builders, traders, explorers and rival factions shape a shared fantasy world.

[**Explore the world**](https://lusoris.github.io/guilded-frontier/) · [Play locally](#play-locally) · [Roadmap](docs/ROADMAP.md) · [Contribute](CONTRIBUTING.md)

![Concept art of Charter Landing overlooking the crystal spire](docs/art/valley.jpg)

*Concept art. The playable build currently uses a terminal. The native 3D client is in development.*

## Choose your path

Build a home in a forest settlement. Scout a mountain pass for a caravan. Delve alone into a lost citadel, or join a raid that takes a coordinated team to clear.

The design connects these paths through local economies. Waystones can carry a traveler home, but a wagonload of ore still needs a road. When a mine runs dry, the smith, the escort and the guild guarding the pass all feel it.

[See the regions and progression plan](docs/ROADMAP.md) · [Bevy](https://bevy.org/) · [wgpu](https://wgpu.rs/)

## Play locally

Sunspire Frontier Valley is the first test region. This build lets you join the Rust simulation from a terminal.

Install [Rust with rustup](https://rustup.rs/). From the repository root, start a temporary world on your computer.

```sh
cargo run --locked -p gf-server
```

Open a second terminal in the same directory.

```sh
cargo run --locked -p client-tui -- --name Kestrel
```

Type `chat Hello Sunspire`, then `move 300 150`. Try `rest` at Charter Landing. Use `help` for the other commands and `quit` to leave. Stop the server with Ctrl+C. Characters and items live only in memory.

To add four moving players for roughly a minute, run this in another terminal.

```sh
cargo run --locked -p gf-bots -- --count 4 --ticks 1200
```

## How it works

The Rust server advances the world 20 times per second. Clients send actions and receive nearby players and auctions five times per second. [World data](data/world/frontier_valley.ron) defines Charter Landing, the Sunspire dig camp and the veins. The [simulation](crates/gf-sim/src/lib.rs) handles combat, harvesting, crafting and auction settlement.

The server listens on loopback. Keep it local. It has no account authentication or durable saves. No database or AI service is needed to play.

## Verify the build

With Python 3 installed, run the workspace tests and a live terminal session with four bots.

```sh
cargo test --locked --workspace
cargo build --locked --workspace
python3 tools/smoke.py
```

**Guilded Frontier** (GIL-did fron-TEER) takes its name from the guilds building towns at the edge of the gold rush.

[Code license](LICENSE) · [Concept art credits and terms](docs/art/README.md)
