"""Run a real terminal and bot session against a disposable loopback zone."""
import os
from pathlib import Path
import re
import socket
import subprocess as sp
import time

ROOT = Path(__file__).resolve().parents[1]
BIN = ROOT / os.environ.get("CARGO_TARGET_DIR", "target") / "debug"


def launch(name, *args):
    return sp.Popen([BIN / name, *args], cwd=ROOT, stdin=sp.PIPE,
                    stdout=sp.PIPE, stderr=sp.STDOUT, text=True)


def stop(proc):
    if proc.poll() is None:
        proc.terminate()
    try:
        proc.wait(timeout=3)
    except sp.TimeoutExpired:
        proc.kill()
        proc.wait(timeout=3)


def main():
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    addr = f"127.0.0.1:{port}"
    server = launch("gf-server", "--bind", addr, "--clickhouse", "none")
    try:
        for _ in range(100):
            if server.poll() is not None:
                raise RuntimeError(server.stdout.read())
            try:
                with socket.create_connection(("127.0.0.1", port), timeout=0.1):
                    break
            except OSError:
                time.sleep(0.05)
        else:
            raise TimeoutError("Zone never listened")
        player = launch("client-tui", "--addr", addr, "--name", "Kestrel")
        try:
            player.stdin.write("chat HelloSunspire\nmove 300 150\n")
            player.stdin.flush()
            bots = launch("gf-bots", "--addr", addr, "--count", "4", "--ticks", "24")
            try:
                report, _ = bots.communicate(timeout=15)
                print(report)
                if bots.returncode or not re.search(r"intents_sent=96\b.*snapshots_received=[1-9]", report):
                    raise RuntimeError("The four bots did not complete their run")
            finally:
                stop(bots)
            out, _ = player.communicate("quit\n", timeout=5)
            print(out)
            if player.returncode or not all(item in out for item in
                ("[SERVER] Connected!", "tick=20Hz", "[SNAP", "HelloSunspire")):
                raise RuntimeError("Missing handshake, chat echo or snapshot")
        finally:
            stop(player)
    finally:
        stop(server)


if __name__ == "__main__":
    main()
