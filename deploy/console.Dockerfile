# Caddy with its standard modules, built from the versions and checksums in deploy/console/caddy: the official image
# is built with older releases of Go and of modules whose fixes an install's front door needs.
FROM golang:1.27.5-alpine@sha256:8a75a689dd0c842764e6df05ff6d8a06fd2c2824f3668352f747bef28e6b39fa AS caddy
ENV CGO_ENABLED=0 GOTOOLCHAIN=local GOFLAGS=-mod=readonly
WORKDIR /src
COPY deploy/console/caddy/go.mod deploy/console/caddy/go.sum ./
RUN go mod download && go mod verify
COPY deploy/console/caddy/main.go ./
# The tags Caddy's own releases are built with leave out database drivers of its certificate authority.
RUN go build -tags nobadger,nomysql,nopgx -trimpath -ldflags="-s -w -buildid=" -o /caddy .
COPY deploy/console/caddy-notices.sh /caddy-notices.sh
RUN sh /caddy-notices.sh /caddy > /THIRD-PARTY-NOTICES-caddy.txt

FROM node:24.24.0-alpine@sha256:deb5d6677935319519001805859a80efb24b45a7e9e291f574809f3b938eba6f AS build
WORKDIR /app
RUN corepack enable
COPY package.json pnpm-lock.yaml pnpm-workspace.yaml ./
COPY patches ./patches
# Checks the lockfile against pnpm's supply-chain rules, such as the least age of a release, which takes the registry.
RUN pnpm fetch --frozen-lockfile
COPY . .
# The same lockfile again: pnpm doesn't take over the check made before the workspace's projects were there.
RUN pnpm install --offline --frozen-lockfile --trust-lockfile --filter kaeso-console...
RUN pnpm --filter kaeso-console... build \
  && rm -rf apps/console/dist/.vite \
  && find apps/console/dist -name '*.map' -delete \
  && node deploy/console/pack.mjs apps/console/dist/assets \
  && node scripts/notices.mjs npm "Kaeso console: third-party notices" kaeso-console > /app/THIRD-PARTY-NOTICES.txt

FROM alpine:3.25.1@sha256:deacde40308b959536d03736c06b3d40e090189155a25fe244ec5c606cf9dc2e
ARG VERSION=dev
ARG CADDY=
LABEL org.opencontainers.image.title="Kaeso console" \
      org.opencontainers.image.description="The web console for the Kaeso gateway." \
      org.opencontainers.image.version="${VERSION}" \
      org.opencontainers.image.source="https://github.com/logicplanes/kaeso" \
      org.opencontainers.image.url="https://kaeso.app" \
      org.opencontainers.image.documentation="https://docs.kaeso.app" \
      org.opencontainers.image.licenses="MIT AND Apache-2.0 AND OFL-1.1" \
      app.kaeso.caddy="${CADDY}"
RUN apk add --no-cache ca-certificates mailcap \
  && addgroup -S console && adduser -S -G console -H -s /sbin/nologin console \
  && mkdir -p /etc/caddy /srv /var/lib/console/data /var/lib/console/config /usr/share/doc/kaeso-console \
  && chown -R console:console /var/lib/console
ENV XDG_DATA_HOME=/var/lib/console/data XDG_CONFIG_HOME=/var/lib/console/config
COPY --from=caddy --chmod=0555 /caddy /usr/bin/caddy
COPY --chmod=0444 deploy/console/Caddyfile /etc/caddy/Caddyfile
COPY --chmod=0444 deploy/console/edge.Caddyfile /etc/caddy/edge.Caddyfile
COPY --chmod=0555 deploy/console/serve.sh /usr/local/bin/kaeso-console
COPY --chmod=0555 deploy/console/edge.sh /usr/local/bin/kaeso-edge
COPY --from=build --chmod=0555 /app/apps/console/dist /srv
COPY --from=build --chmod=0444 /app/THIRD-PARTY-NOTICES.txt /usr/share/doc/kaeso-console/
COPY --from=caddy --chmod=0444 /THIRD-PARTY-NOTICES-caddy.txt /usr/share/doc/kaeso-console/
COPY --chmod=0444 LICENSE NOTICE.md packages/ui/LICENSE-Apache-2.0.txt packages/ui/brand-assets.json packages/ui/src/styles/fonts/LICENSE-Inter.txt packages/ui/src/styles/fonts/LICENSE-GeistMono.txt /usr/share/doc/kaeso-console/
USER console
RUN caddy validate --config /etc/caddy/Caddyfile --adapter caddyfile \
  && KAESO_GATEWAY_UPSTREAM=kaeso-gateway:8080 KAESO_CONSOLE_UPSTREAM=kaeso-console:3000 \
     caddy validate --config /etc/caddy/edge.Caddyfile --adapter caddyfile
EXPOSE 3000
HEALTHCHECK --interval=15s --timeout=3s --start-period=5s --start-interval=1s CMD ["wget", "-qO-", "http://127.0.0.1:3000/healthz"]
CMD ["/usr/local/bin/kaeso-console"]
