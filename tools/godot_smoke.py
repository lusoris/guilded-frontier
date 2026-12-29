"""Run a disposable Godot bridge check against a local Rust zone on Linux."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

from smoke import ROOT, zone


def probe(game, port):
    client = ROOT / "clients/client-godot"
    (game / "project.godot").write_text(
        'config_version=5\n[application]\nconfig/name="Frontier bridge test"\n',
        encoding="utf-8",
    )
    (game / ".godot").mkdir()
    (game / ".godot/extension_list.cfg").write_text("res://frontier.gdextension\n")
    shutil.copyfile(client / "frontier.gdextension", game / "frontier.gdextension")
    shutil.copyfile(client / "tests/pier.gd", game / "pier.gd")
    extension = Path("bridge/target/debug/libfrontier_bridge.so")
    (game / extension).parent.mkdir(parents=True)
    shutil.copyfile(client / extension, game / extension)
    result = subprocess.run(
        [os.environ.get("GODOT", "godot"), "--headless", "--path", game,
         "--script", "res://pier.gd"],
        env={**os.environ, "GF_TEST_PORT": str(port)},
        check=False, timeout=25, text=True, stdout=subprocess.PIPE,
    )
    print(result.stdout, flush=True)
    result.check_returncode()
    if "signed by Kestrel#1001)" not in result.stdout:
        raise RuntimeError("The zone did not confirm the maker's mark")


if __name__ == "__main__":
    with zone() as address, tempfile.TemporaryDirectory() as folder:
        probe(Path(folder), int(address.rsplit(":", 1)[1]))
