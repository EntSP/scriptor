# syntax=docker/dockerfile:1.7

# ── Build stage ───────────────────────────────────────────────────────
FROM rust:1.93-alpine3.23 AS builder
RUN apk add --no-cache musl-dev openssl-dev pkgconfig
WORKDIR /build

# Copy sibling crates Scriptor expects to find as worker binaries.
# Scriptor invokes them as subprocesses; baking them into the image
# means a single deployable artefact.
COPY markdoc        /build/markdoc
COPY markdoc-pdf    /build/markdoc-pdf
COPY pdf-stamp      /build/pdf-stamp
COPY flux-types     /build/flux-types
COPY scriptor       /build/scriptor

ENV SQLX_OFFLINE=true
RUN cd /build/markdoc-pdf && cargo build --release --bin markdoc-pdf
RUN cd /build/pdf-stamp   && cargo build --release --bin pdf-stamp
RUN cd /build/scriptor    && cargo build --release --bin scriptor

# ── Runtime stage ─────────────────────────────────────────────────────
FROM alpine:3.23
RUN apk add --no-cache ca-certificates && \
    addgroup -S scriptor && adduser -S scriptor -G scriptor && \
    mkdir -p /var/lib/scriptor/scratch && \
    chown -R scriptor:scriptor /var/lib/scriptor

COPY --from=builder /build/markdoc-pdf/target/release/markdoc-pdf /usr/local/bin/markdoc-pdf
COPY --from=builder /build/pdf-stamp/target/release/pdf-stamp     /usr/local/bin/pdf-stamp
COPY --from=builder /build/scriptor/target/release/scriptor       /usr/local/bin/scriptor
COPY scriptor/config /etc/scriptor

USER scriptor
ENV SCRIPTOR__SERVER__HOST=0.0.0.0 \
    SCRIPTOR__SERVER__PORT=3005
EXPOSE 3005

WORKDIR /etc/scriptor
ENTRYPOINT ["/usr/local/bin/scriptor"]
