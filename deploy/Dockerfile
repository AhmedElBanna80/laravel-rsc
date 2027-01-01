# syntax=docker/dockerfile:1
# An app and its Node process in one image. docs/deploying.md explains it.
#
#   docker build -f deploy/Dockerfile --build-arg BIN=my-app -t my-app .
#
# Your own app has this folder too, next to its Cargo.toml. BIN is the `name` in that file.
# APP is only for a repository in which the app is a folder, as the examples are here.

FROM node:24-trixie-slim AS scripts
ARG APP=.
WORKDIR /src
COPY . .
# The examples take the npm package from this repository, and its own packages build it.
RUN [ "$APP" = . ] || npm ci --no-audit --no-fund
WORKDIR /src/$APP
RUN npm ci --no-audit --no-fund
RUN npm run build:ssr
# Only what the program reads while it runs.
RUN mkdir -p /app/storage/app /app/resources /app/bootstrap \
  && mv public /app/public && mv resources/views /app/resources/views && mv bootstrap/ssr /app/bootstrap/ssr \
  && if [ -d lang ]; then mv lang /app/lang; fi

FROM rust:1-trixie AS program
ARG APP=.
ARG BIN
WORKDIR /src
COPY . .
WORKDIR /src/$APP
# These caches stay on the computer that builds, and are not in the image. Cargo goes by the time of a file, and the cache may be
# from another version: with new times it compiles the app itself again, and only takes the packages of others from there.
RUN --mount=type=cache,target=/target,sharing=locked --mount=type=cache,target=/usr/local/cargo/registry \
  find /src -type f -exec touch {} + && CARGO_TARGET_DIR=/target cargo build --release --locked --bin "${BIN:?Say --build-arg BIN=, the name in your Cargo.toml}" \
  && cp "/target/release/$BIN" /program

FROM node:24-trixie-slim
# To reach other services by https.
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=scripts --chown=node:node /app .
COPY --from=program /program ./app
COPY --chmod=755 deploy/start.sh ./
ENV APP_ENV=production APP_DEBUG=false INERTIA_SSR=true NODE_ENV=production SERVER_HOST=0.0.0.0
USER node
EXPOSE 8000
HEALTHCHECK --interval=10s --start-period=30s CMD ["node", "-e", "fetch(`http://127.0.0.1:${process.env.SERVER_PORT ?? 8000}/up`).then(({ ok }) => process.exit(ok ? 0 : 1), () => process.exit(1))"]
CMD ["./start.sh"]
