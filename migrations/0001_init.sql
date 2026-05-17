-- Render-job lifecycle. Append-only — completion sets fields on
-- the row, never replaces it.

CREATE TYPE render_status AS ENUM (
    'pending',
    'running',
    'succeeded',
    'failed',
    'cancelled'
);

CREATE TABLE render_jobs (
    id                   UUID PRIMARY KEY,
    document_id          TEXT        NOT NULL,
    document_version     TEXT        NOT NULL,
    style                TEXT        NOT NULL,
    status               render_status NOT NULL DEFAULT 'pending',
    requested_by         TEXT        NOT NULL,
    recipient_identifier TEXT,
    recipient_name       TEXT,
    recipient_email      TEXT,
    created_at           TIMESTAMPTZ NOT NULL DEFAULT now(),
    started_at           TIMESTAMPTZ,
    completed_at         TIMESTAMPTZ,
    error                TEXT,
    output_asset_id      TEXT
);

CREATE INDEX render_jobs_status_idx ON render_jobs (status);
CREATE INDEX render_jobs_document_id_idx ON render_jobs (document_id);
CREATE INDEX render_jobs_requested_by_idx ON render_jobs (requested_by);

CREATE TABLE audit_logs (
    id           UUID PRIMARY KEY,
    actor        TEXT        NOT NULL,
    action       TEXT        NOT NULL,
    target       TEXT        NOT NULL,
    details      JSONB       NOT NULL DEFAULT '{}'::jsonb,
    occurred_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX audit_logs_actor_idx     ON audit_logs (actor);
CREATE INDEX audit_logs_occurred_idx  ON audit_logs (occurred_at DESC);
