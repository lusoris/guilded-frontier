"""Run the headless Bevy client against a disposable zone."""
import os
import subprocess

from smoke import ROOT, zone

if __name__ == "__main__":
    with zone() as address:
        subprocess.run(
            [ROOT / "clients/client-bevy/target/debug/client-bevy"],
            env={**os.environ, "GF_TEST_PORT": address.rsplit(":", 1)[1]},
            timeout=25,
            check=True,
        )
