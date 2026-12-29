"""Run a real terminal and bot session against a disposable loopback zone."""
from contextlib import contextmanager
import os
from pathlib import Path
import queue
import re
import socket
import subprocess as sp
import threading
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


class Terminal:
    """Match acknowledgements instead of sleeping between simulated keystrokes."""

    def __init__(self, addr, name):
        self.proc = launch("client-tui", "--addr", addr, "--name", name)
        self.lines = queue.Queue()
        self.reader = threading.Thread(target=self.read, daemon=True)
        self.reader.start()

    def read(self):
        for line in self.proc.stdout:
            self.lines.put(line.rstrip())
        self.lines.put(None)

    def expect(self, pattern, command=None):
        if command:
            self.proc.stdin.write(command + "\n")
            self.proc.stdin.flush()
        deadline = time.monotonic() + 5
        for _ in range(100):
            try:
                line = self.lines.get(timeout=max(0, deadline - time.monotonic()))
            except queue.Empty as err:
                raise TimeoutError(pattern) from err
            if line is None:
                raise RuntimeError(f"Disconnected waiting for {pattern}")
            if match := re.search(pattern, line):
                print(line)
                return match
            if "[REJECTED]" in line:
                raise RuntimeError(line)
        raise RuntimeError(f"No match for {pattern}")

    def close(self):
        stop(self.proc)
        self.reader.join(timeout=2)


def trade(addr):
    seller = Terminal(addr, "Kestrel")
    try:
        buyer = Terminal(addr, "Rowan")
        try:
            seller.expect(r"Welcome to Charter Landing")
            buyer.expect(r"Welcome to Charter Landing")
            seller.expect("too far to prospect", "prospect sunspire_aether_01")
            deed = seller.expect(r"minted for pier! UUID=([0-9a-f-]+)", "prospect pier")[1]
            buyer.expect("already has an active Prospector Deed", "prospect pier")
            seller.expect("Harvested 1 from pier", "harvest pier")
            seller.expect("signed by Kestrel#1001", "craft recipe_ley_tonic_t1")
            seller.expect("Rested at The Hearthstone Inn", "rest")
            lot = seller.expect(r"Auction #(\d+)\].*status=Open", f"auction {deed} 100")[1]
            buyer.expect(f"Auction #{lot}.*status=Open")
            buyer.expect("only the assigned Auctioneer", f"gavel {lot}")
            buyer.expect(f"Auction #{lot}.*high_bid=120", f"bid {lot} 120")
            for status in ("GoingOnce", "GoingTwice", "Settled"):
                seller.expect(f"Auction #{lot}.*status={status}.*high_bid=120", f"gavel {lot}")
            buyer.expect(f"Auction #{lot}.*status=Settled.*high_bid=120")
            seller.expect("already finalized", f"gavel {lot}")
        finally:
            buyer.close()
    finally:
        seller.close()


@contextmanager
def zone():
    """Start a fresh loopback zone and close it even when the client fails."""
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
        yield addr
    finally:
        stop(server)


def main():
    with zone() as addr:
        trade(addr)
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


if __name__ == "__main__":
    main()
