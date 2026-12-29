# Public Playtest Edge Tunnel Guardrail (Risk R-08)

Never expose your homelab residential IP directly to public playtesters.
Terminate public traffic on a $4–$6/mo DDoS-filtered VPS forwarded over WireGuard
to your homelab host, and keep Grafana/ClickHouse/Postgres bound strictly to private interfaces.
