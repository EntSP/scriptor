# Scriptor

PDF rendering service for the EntSP platform. Subscribes to render
requests on the NATS bus, drives `markdoc-pdf` (canonical render) and
optionally `pdf-stamp` (per-recipient personalisation), and publishes
the result back to consumers.

```
                   NATS bus
   ┌───────┬────┬───────┬───────┬──────┬──────┬───────┐
   │adeptus│arca│artemis│genesis│pactum│sparta│nuntius│  ← peer services
   └───────┴────┴───────┴───────┴──────┴──────┴───────┘
                              │
                          scriptor                 ← this service
                          ┌───┴───┐
                          ▼       ▼
                   markdoc-pdf  pdf-stamp          ← worker subprocesses
                   (cached PDF) (per-recipient)
```

## Build & Test

Run inside the toolbox container (matches the platform convention):

```sh
toolbox run -c arca-dev bash
SQLX_OFFLINE=true cargo check
SQLX_OFFLINE=true cargo clippy -- -D warnings
SQLX_OFFLINE=true cargo test
cargo fmt --all --check
```

`SQLX_OFFLINE=true` is required because there's no live database
during development.

## Architecture

- **Single-process server**: HTTP/GraphQL frontend + an in-process
  NATS JetStream consumer. v0 doesn't use Arca's clap dual-mode
  pattern — it's not needed unless render concurrency starts
  saturating one process.
- **Worker invocation**: `markdoc-pdf` and `pdf-stamp` are baked into
  the runtime container at `/usr/local/bin/`. Scriptor shells out
  per render — fast cold start, simple resource isolation, no shared
  Rust runtime.
- **Persistence**: `render_jobs` + `audit_logs` tables. Jobs progress
  `pending → running → succeeded | failed | cancelled`.
- **Port 3005**, env prefix `SCRIPTOR__`, NATS streams:
  `SCRIPTOR_EVENTS` (platform events), `SCRIPTOR_JOBS` (work queue).

### Module layout

```
src/
├── main.rs              # HTTP server + spawns NATS consumer
├── lib.rs               # AppState
├── config.rs            # AppConfig (server, db, nats, keto, pactum, render, stamp, observability)
├── error.rs             # ScriptorError
├── types.rs, models.rs  # Domain types
├── platform_events.rs   # RenderRequested / Succeeded / Failed
├── observability.rs, events.rs
├── keto.rs, pactum_client.rs
├── render.rs            # RenderDriver — markdoc-pdf + pdf-stamp orchestration
├── jobs.rs              # NATS JetStream consumer for SCRIPTOR_JOBS
├── db/                  # DatabaseManager, FromRow models, repositories
│   └── repositories/    # render_job, audit
├── graphql/             # schema, query, mutation (enqueueRender + renderJob)
├── handlers/            # health (healthz/readyz), render (POST /render synchronous)
└── middleware/          # auth (SubjectContext), rate_limit (TODO)
```

### Key patterns

- **Source materialisation lives in the consumer**, not the driver.
  `render::RenderDriver` takes paths and runs the binary; getting the
  source from Adeptus, fetching style from the styles store, and
  pointing assets at the right resolver chain are caller concerns.
- **Worker timeouts** enforced via `tokio::time::timeout`; bounded by
  `[render] timeout_seconds` (default 120).
- **Output size limits** checked after render via `[render] max_output_bytes`
  so a runaway document can't fill disk or exceed bus payload caps.
- **Two render paths**:
  1. `enqueueRender` GraphQL mutation → persisted job → bus → consumer → publish result event.
  2. `POST /render` for synchronous one-off renders (testing / interactive). No persistence.

## Database

1 sqlx migration in `migrations/`. Tables: `render_jobs`, `audit_logs`.

## Deployment

- **Dockerfile**: Multi-stage `rust:1.93-alpine3.23` → `alpine:3.23`
  runtime. Bakes `markdoc-pdf` and `pdf-stamp` binaries into
  `/usr/local/bin/` so a single image deploys the whole render
  pipeline. Exposes 3005.
- **Helm chart**: `charts/scriptor/` — single deployment with HPA
  (default 2-10 replicas, 70% CPU target). Backed by an `emptyDir`
  scratch volume per pod.

## Followups

- [ ] Source materialisation: fetch from Adeptus by `(document_id, document_version)` in `JobConsumer::handle`.
- [ ] Style resolution: pull from the styles store keyed by `style` field, write to scratch as TOML.
- [ ] Asset resolver chain: build a `markdoc-pdf` `--assets-root` URI per request (composite Arca + HTTP fallback).
- [ ] Output handoff: upload finished PDF to Arca, set `output_asset_id` on the job, publish `RenderSucceeded`.
- [ ] Real `keto.check` and `pactum.has_active_consent` calls (currently permissive).
- [ ] Three-tier governor rate limit (lift from Arca).
- [ ] OTLP export wiring in `observability::init`.
- [ ] `enqueueRender` mutation publishes to `SCRIPTOR_JOBS` (currently only persists the row).
