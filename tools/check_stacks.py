"""Render each server comparison without starting containers or reading local secrets."""
import argparse
import json
import os
import re
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SHARED = {"grafana", "clickhouse", "otel-collector"}


def validate_postgres(service):
    # The official image uses a versioned PGDATA below this directory since 18.
    mounts = service.get("volumes", [])
    if (len(mounts) != 1 or mounts[0].get("type") != "volume"
            or mounts[0].get("target") != "/var/lib/postgresql"
            or mounts[0].get("read_only", False)):
        raise SystemExit("PostgreSQL needs one writable volume at /var/lib/postgresql")


def check(filename, expected):
    env = {"PATH": os.environ["PATH"], "GF_CLICKHOUSE_PASSWORD": "fixture",
           "GF_GRAFANA_PASSWORD": "fixture"}
    if "postgres" in expected:
        env["GF_POSTGRES_PASSWORD"] = "fixture"
    result = subprocess.run(
        ["docker", "compose", "--env-file", os.devnull, "-f", f"infra/{filename}",
         "config", "--format", "json"],
        cwd=ROOT, env=env, text=True, capture_output=True, timeout=30,
    )
    if result.returncode:
        raise SystemExit(result.stderr)
    model = json.loads(result.stdout)
    actual = set(model["services"])
    if actual != SHARED | expected:
        raise SystemExit(f"{filename}: unexpected service set {sorted(actual)}")
    storage = {"clickhouse": "ch_data", "grafana": "grafana_data",
               "postgres": "pg19_data", "spacetimedb": "stdb_data"}
    for name, service in model["services"].items():
        volumes = [v["source"] for v in service.get("volumes", []) if v["type"] == "volume"]
        if volumes != ([storage[name]] if name in storage else []):
            raise SystemExit(f"{filename}: unexpected volume for {name}")
    if "postgres" in expected:
        validate_postgres(model["services"]["postgres"])
    print(filename, *sorted(actual))
    return {name: model["services"][name] for name in SHARED}


BACKENDS = {"docker-compose.yml": {"spacetimedb"},
            "docker-compose.ecs.yml": {"postgres", "redis"}}


def conflicts(filename, existing):
    return set(existing) - SHARED - BACKENDS[filename]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--before-start", choices=BACKENDS)
    filename = parser.parse_args().before_start
    if filename:
        check(filename, BACKENDS[filename])
        existing = subprocess.check_output(
            ["docker", "compose", "-f", f"infra/{filename}", "ps", "--all",
             "--orphans", "--services"], cwd=ROOT, text=True, timeout=30,
        )
        if extra := conflicts(filename, existing.splitlines()):
            raise SystemExit(f"Other project services found: {sorted(extra)}. See infra/README.md.")
        return
    shared = []
    for name, services in BACKENDS.items():
        shared.append(check(name, services))
        if conflicts(name, SHARED | services):
            raise SystemExit("a clean start must be allowed")
        for other, leftover in BACKENDS.items():
            if name != other and conflicts(name, leftover) != leftover:
                raise SystemExit("a leftover backend must block startup")
    if shared[0] != shared[1]:
        raise SystemExit("the two runs must use the same telemetry")
    env = shared[0]["grafana"]["environment"]
    plugin = env.get("GF_PLUGINS_PREINSTALL_SYNC", "")
    if not re.fullmatch(r"grafana-clickhouse-datasource@[0-9]+[.][0-9]+[.][0-9]+", plugin):
        raise SystemExit("Grafana must install a pinned ClickHouse plugin before provisioning")


if __name__ == "__main__":
    main()
