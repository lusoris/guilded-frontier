# Test the pier in Bevy

Kestrel joins a disposable Rust zone and asks for the pier deed. Once the zone confirms it, the client harvests a crystal and crafts a tonic. The last response must name Kestrel as its maker.

The probe uses [Bevy](https://bevy.org/) 0.20.1. It takes the fixed update rate from the server welcome and advances one simulated tick per action. The server decides whether each action succeeded. The probe opens no window and does not measure frame rate or network latency.

## Run on Linux

From the repository root, use the pinned Rust toolchain and Python 3.

```sh
cargo build --locked -p gf-server
cargo build --locked --manifest-path clients/client-bevy/Cargo.toml --target-dir clients/client-bevy/target
python3 tools/bevy_smoke.py
```

Look for three confirmed actions and the server tick rate. Run the [Godot probe](../client-godot/README.md) to compare the same journey through the native extension.

## Check the prototype

```sh
cargo test --locked --manifest-path clients/client-bevy/Cargo.toml
cargo deny --manifest-path clients/client-bevy/Cargo.toml --all-features --config deny.toml check
```

The optional `renderer` feature includes the dependency set for the planned 3D comparison. The license check covers it even when the smoke test runs headlessly. [Third-party notices and source archives](THIRD-PARTY.txt) cover the exact versions in [the client exception list](deny.exceptions.toml). Guilded Frontier code stays under EUPL-1.2.
