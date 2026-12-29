# Compare the two server stacks

The [local Rust zone](../README.md#play-locally) runs without Docker. These Compose files provision dependencies for the [recovery comparison](https://github.com/lusoris/guilded-frontier/issues/4). Neither backend stores the playable zone yet.

Export distinct local values for `GF_CLICKHOUSE_PASSWORD` and `GF_GRAFANA_PASSWORD`. Set `GF_POSTGRES_PASSWORD` only for the ECS run. Keep these values out of Git.

| Run | Start | Stop before switching | Storage and messaging |
| --- | --- | --- | --- |
| SpacetimeDB | `just up` | `just down` | SpacetimeDB |
| Rust ECS with Lightyear | `just up-ecs` | `just down-ecs` | PostgreSQL and Redis |

Both runs include [the same telemetry services](docker-compose.telemetry.yml). Stop the first run before starting the second. Both use the same project and telemetry volumes. The stop commands preserve data. Run `python3 tools/check_stacks.py` to check the service lists without starting containers.

## Switching from the combined stack

Both start commands check for leftover containers, including stopped ones. If the old ECS run included SpacetimeDB, inspect the project with `docker compose -f infra/docker-compose.yml ps --all --orphans`. After confirming that all listed containers belong to the comparison, run `docker compose -f infra/docker-compose.yml down --remove-orphans` once. This removes the old containers and preserves named volumes. Use the matching stop command in the table for subsequent runs.

## Reuse before adding a service

Keep simulation, item ownership and trade settlement in Rust. Redis is the ECS broker candidate. [Rueidis](https://github.com/redis/rueidis) is a Go client for that server. A cache entry cannot decide who owns an item.

For a Go service outside the simulation, start with [Golusoris’s service example](https://github.com/plurano/golusoris/tree/main/examples/minimal). Select only the modules the service needs.

| Need | Existing provider |
| --- | --- |
| Redis client and lifecycle | [cache/redis](https://github.com/plurano/golusoris/tree/main/cache/redis) wraps Rueidis |
| Cross-replica notifications | [realtime/pubsub/redis](https://github.com/plurano/golusoris/tree/main/realtime/pubsub/redis) |
| PostgreSQL connections | [db/pgx](https://github.com/plurano/golusoris/tree/main/db/pgx) |
| Tracing and metrics | [otel](https://github.com/plurano/golusoris/tree/main/otel) |
| Retry-safe requests | [idempotency](https://github.com/plurano/golusoris/tree/main/idempotency) |

When a shared capability is missing, link the provider issue from the game task and test the change in Golusoris first. Pin its release in the consumer. Keep game rules and integration tests here.
