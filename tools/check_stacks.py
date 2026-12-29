"""Render each server comparison without starting containers or reading local secrets."""
import os
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SHARED = {"grafana", "clickhouse", "otel-collector"}


def check(filename, expected, postgres=False):
    env = {"PATH": os.environ["PATH"], "GF_CLICKHOUSE_PASSWORD": "fixture",
           "GF_GRAFANA_PASSWORD": "fixture"}
    if postgres:
        env["GF_POSTGRES_PASSWORD"] = "fixture"
    result = subprocess.run(
        ["docker", "compose", "--env-file", os.devnull, "-f", f"infra/{filename}",
         "config", "--services"],
        cwd=ROOT, env=env, text=True, capture_output=True, timeout=30,
    )
    if result.returncode:
        raise SystemExit(result.stderr)
    actual = set(result.stdout.splitlines())
    if actual != SHARED | expected:
        raise SystemExit(f"{filename}: unexpected service set {sorted(actual)}")
    print(filename, *sorted(actual))


if __name__ == "__main__":
    check("docker-compose.yml", {"spacetimedb"})
    check("docker-compose.ecs.yml", {"postgres", "redis"}, postgres=True)
