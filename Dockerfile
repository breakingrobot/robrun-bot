# syntax=docker/dockerfile:1

# --- 1. Interface web (React, dossier ui/) -----------------------------------
FROM node:26-trixie-slim AS ui
WORKDIR /build/ui
COPY ui/package.json ui/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY ui ./
RUN npm run build

# --- 2. Compilation du bot ---------------------------------------------------
FROM rust:1.97-slim-trixie AS build
WORKDIR /build

# Les dépendances sont compilées dans une couche à part : elle reste en cache
# tant que Cargo.toml / Cargo.lock ne changent pas.
COPY Cargo.toml Cargo.lock ./
RUN mkdir src && echo "fn main() {}" > src/main.rs \
    && cargo build --release --locked \
    && rm -rf src target/release/deps/robrun_bot* target/release/robrun-bot*

COPY migrations ./migrations
COPY src ./src
# Commit affiché sur la page « Santé » du site (facultatif) :
# docker build --build-arg GIT_COMMIT=$(git rev-parse HEAD) .
ARG GIT_COMMIT=""
ENV GIT_COMMIT=$GIT_COMMIT
RUN cargo build --release --locked

# --- 3. Image d'exécution ----------------------------------------------------
FROM debian:trixie-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates tzdata \
    && rm -rf /var/lib/apt/lists/*

# Compte sans privilège du bot ; /app/data lui appartient, pour un volume neuf comme sans volume.
RUN useradd --uid 10001 --user-group --no-create-home --home-dir /app --shell /usr/sbin/nologin bot \
    && mkdir -p /app/data \
    && chown -R bot:bot /app

WORKDIR /app
COPY --from=build /build/target/release/robrun-bot /usr/local/bin/robrun-bot
COPY --chmod=755 docker-entrypoint.sh /usr/local/bin/docker-entrypoint.sh
# Interface web servie par le bot (WEB_UI_DIR, /app/ui par défaut).
COPY --from=ui /build/ui/dist /app/ui

# MALLOC_ARENA_MAX : la glibc crée une arène mémoire par thread, qui gonfle la
# mémoire résidente sans gain pour un bot ; deux suffisent.
ENV TZ=Europe/Paris \
    RUST_LOG=info \
    MALLOC_ARENA_MAX=2
# Site web : interface React, API JSON (/api) et /healthz.
EXPOSE 8890

# Toutes les données (base principale, base et fichiers des tickets) sont sous
# /app/data : un seul volume à monter. Les migrations sont appliquées au démarrage.
# Le bot tourne sous le compte `bot`. L'entrée démarre en root, donne à ce compte
# les fichiers des volumes (ceux des images précédentes appartiennent à root),
# puis lâche ses droits : voir docker-entrypoint.sh.
VOLUME ["/app/data"]
ENTRYPOINT ["docker-entrypoint.sh"]
