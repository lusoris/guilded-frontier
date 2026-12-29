# The road out of Charter Landing

The first playable milestone is one valley, one market and one reason to travel between them. The world currently resets when the server stops.

| Stage | What a player can verify | Status |
| --- | --- | --- |
| Local zone | Start the server, join from the terminal and see the other four players in the live test | Playable |
| Spike A · server | Run the same 500-entity workload on SpacetimeDB and Rust ECS with Lightyear and PostgreSQL. Compare p99 ticks, memory, recovery and inventory consistency after a restart. | Planned |
| Spike B · native 3D | Walk from Charter Landing to a vein, use a controller cross-hotbar, harvest and see the result on a second client. Compare Godot 4 with godot-rust and Bevy for frame time, iteration speed and controller accessibility. | In development |
| Caravan routes | Track a shipment across unloaded regions, then reconnect and settle the trade exactly once. | Planned |
| Plugin runtime | Run the same deterministic world extension under ahead-of-time WASM and Pulley without requiring a JIT. | Planned |

Before a public playtest we need persistent accounts, durable inventory and escrow, network limits, reconnect tests and a separate public edge. The current server is for local development.

[Architecture decisions](adr/README.md) · [Local setup](../README.md#play-locally)
