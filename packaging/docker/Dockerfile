FROM rust:1-bookworm AS backend
WORKDIR /build
COPY Cargo.toml Cargo.lock LICENSE ./
COPY api ./api
COPY web/lib/catalog.json ./web/lib/catalog.json
RUN cargo build --locked --release --bin fila-api --bin fila-device

FROM node:24-bookworm-slim AS frontend
WORKDIR /build
ENV NEXT_TELEMETRY_DISABLED=1 FILA_BUNDLE=1
COPY web/package*.json ./
RUN npm ci --no-fund --no-audit
COPY web ./
RUN npm run build

FROM node:24-bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends libssl3 ca-certificates && \
    install -d -o node -g node -m 0700 /var/lib/fila
WORKDIR /app
COPY --from=backend /build/target/release/fila-api /build/target/release/fila-device /usr/local/bin/
COPY --from=frontend /build/.next/standalone/ ./
COPY --from=frontend /build/.next/static/ ./.next/static/
COPY --from=frontend /build/public/ ./public/
COPY LICENSE packaging/docker/start.sh ./
ENV FILA_LOCAL=1 FILA_DATA_DIR=/var/lib/fila NODE_ENV=production NEXT_TELEMETRY_DISABLED=1
USER node
ENTRYPOINT ["/bin/bash","/app/start.sh"]
