# Contributing to Guilded Frontier

To keep the repository fast to compile and free of architectural rot, every PR must respect these hard boundaries:

1. **`gf-types` is the leaf crate.** Never add heavy runtime, async, or engine dependencies to it.
2. **`gf-sim` must stay 100% deterministic and engine-agnostic:**
   * No `std::time::Instant`, `SystemTime`, OS entropy, filesystem I/O, or network sockets.
   * All randomness goes through `gf_sim::rng::SimRng`; all time comes from `Tick`.
   * Zero `.unwrap()` calls in non-test code (`unwrap_used = "deny"`).
3. **No hardcoded balance numbers:** Class stats, ability damage, crafting recipes, vein yields, `LeyTier` modifiers, NPCs, and lore laws belong in `data/` RON files and must pass `just schema`.
4. **Clients are thin presentation shells:** Code under `clients/` may only import `gf-types` and `gf-proto` (plus future prediction helpers)—never `gf-server`, `gf-telemetry`, or database crates.
5. **Client WASM is strictly No-JIT:** Never introduce runtime JIT execution requirements on client builds (preserves post-success console `W^X` portability).

Run `just check` before opening any PR.
