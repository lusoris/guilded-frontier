# Contributing to Guilded Frontier

You can help without installing Rust. Bring a sketch, a question or a playtest observation to [the tavern](https://github.com/lusoris/guilded-frontier/discussions/categories/general). For a reproducible bug, [open an issue](https://github.com/lusoris/guilded-frontier/issues/new) with your platform, build, steps and expected result.

## Choose a first contribution

| Interest | Something small to try |
| --- | --- |
| Rust and simulation | Extend a [simulation test](crates/gf-sim/src/lib.rs) with a rejected action. Check that the item and coin balances stay unchanged. |
| Balance | Compare two harvest yields in the [valley data](data/world/frontier_valley.ron). Report how many tonics each permits and run `just schema`. |
| 3D props | Sketch a market crate for a two-metre grid. Share a silhouette and scale reference before detailing a Blender model or exporting glTF. |
| Icons and UI | Draw an ore icon as SVG. Show it at 16 and 32 pixels on Charter Slate (`#1B1F26`). Test the outline without color. |
| Audio | Record an original hammer strike. Keep the unprocessed 48 kHz, 24-bit WAV master and note the recording conditions. |
| Lore and translation | Write one clue in [Mira’s voice](data/lore/canon/npcs.ron). Check what she knows against the [world laws](data/lore/laws/core_laws.ron). |

Share [art and audio previews](https://github.com/lusoris/guilded-frontier/discussions/categories/show-and-tell) or propose [lore and design ideas](https://github.com/lusoris/guilded-frontier/discussions/categories/ideas). Say how you want to be credited, including if you prefer no public credit. Read the [asset guide](docs/art/README.md) before submitting media.

## Sending code

Project code uses [EUPL-1.2](LICENSE). Keep third-party notices intact. Sign off your commits with `git commit -s` and explain what you tested. Link the issue or discussion that motivated your change.

For the [pier trade](README.md#sell-your-first-mining-deed), run `cargo build --locked --workspace` followed by `python3 tools/smoke.py`. The test starts its own server, seller and bidder.

## Code boundaries

1. **`gf-types` is the leaf crate.** Never add heavy runtime, async, or engine dependencies to it.
2. **`gf-sim` must stay 100% deterministic and engine-agnostic:**
   * No `std::time::Instant`, `SystemTime`, OS entropy, filesystem I/O, or network sockets.
   * All randomness goes through `gf_sim::rng::SimRng`; all time comes from `Tick`.
   * Zero `.unwrap()` calls in non-test code (`unwrap_used = "deny"`).
3. **No hardcoded balance numbers:** Class stats, ability damage, crafting recipes, vein yields, `LeyTier` modifiers, NPCs, and lore laws belong in `data/` RON files and must pass `just schema`.
4. **Clients are thin presentation shells:** Code under `clients/` may only import `gf-types` and `gf-proto` (plus future prediction helpers)—never `gf-server`, `gf-telemetry`, or database crates.
5. **Client WASM is strictly No-JIT:** Never introduce runtime JIT execution requirements on client builds (preserves post-success console `W^X` portability).

Run `just check` before opening any PR.
