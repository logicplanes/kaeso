# Docker Compose, Apache-2.0, run by the updater's compose runner; checksums from the release's checksums.txt. Its licence and
# notice are in deploy/licenses, in a folder named after the version. A step downloads it because ADD never tries again.
FROM --platform=$BUILDPLATFORM alpine:3.25.1@sha256:deacde40308b959536d03736c06b3d40e090189155a25fe244ec5c606cf9dc2e AS compose
ARG TARGETARCH
ARG COMPOSE_VERSION=5.6.1
RUN case "$TARGETARCH" in \
      amd64) arch=x86_64 sum=47737f4236e6d3ccea7291995203f8f018058783b4c3a9469119811a0b5db8c0 ;; \
      arm64) arch=aarch64 sum=42cfa75f51ad0ccf290bad37899e0038a8c10a0069e85233ecc1d53e3ff1347d ;; \
      *) echo "No Docker Compose for $TARGETARCH" >&2; exit 1 ;; \
    esac \
 && url="https://github.com/docker/compose/releases/download/v${COMPOSE_VERSION}/docker-compose-linux-$arch" \
 && set -- 5 15 30 60 \
 && until wget -q -T 30 -O /docker-compose "$url"; do [ $# -gt 0 ] || exit 1; sleep "$1"; shift; done \
 && echo "$sum  /docker-compose" | sha256sum -c -
COPY deploy/licenses/docker-compose-${COMPOSE_VERSION}/ /licenses/docker-compose/

FROM rust:1.100.1-slim-trixie@sha256:bdf548b9314415469f081d13981d641e7720fb716ca288af2006993cdf8fd819 AS chef
RUN cargo install cargo-chef --version 0.1.78 --locked \
 && rm -rf /usr/local/cargo/registry
WORKDIR /src
ENV SQLX_OFFLINE=true

FROM chef AS plan
COPY . .
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS build
ARG PROFILE=release
COPY --from=plan /src/recipe.json recipe.json
RUN cargo chef cook --profile "${PROFILE}" --locked -p kaeso-updater --recipe-path recipe.json
COPY . .
RUN cargo build --profile "${PROFILE}" --locked -p kaeso-updater \
 && cp "target/${PROFILE}/kaeso-updater" /kaeso-updater \
 && mkdir /doc \
 && cargo metadata --format-version 1 --locked --filter-platform "$(rustc -vV | sed -n 's/^host: //p')" \
  | cargo run --quiet --profile "${PROFILE}" --locked -p kaeso-notices -- "Kaeso updater: third-party notices" kaeso-updater > /doc/THIRD-PARTY-NOTICES.txt \
 && cp LICENSE NOTICE.md /doc/ \
 && rm -rf target \
 && mkdir -p /dirs/kaeso /dirs/maintenance /dirs/state

FROM gcr.io/distroless/cc-debian13:nonroot@sha256:147226966a55b5d45e282d5c504872f2b0abcc2ef2a3a7eba44f8e175f872bdd
ARG VERSION=dev
LABEL org.opencontainers.image.title="Kaeso updater" \
      org.opencontainers.image.description="The optional Kaeso updater: verifies a Kaeso release and switches a Docker Compose install to it." \
      org.opencontainers.image.version="${VERSION}" \
      org.opencontainers.image.source="https://github.com/logicplanes/kaeso" \
      org.opencontainers.image.url="https://kaeso.app" \
      org.opencontainers.image.documentation="https://docs.kaeso.app" \
      org.opencontainers.image.licenses="MIT AND Apache-2.0"
COPY --from=build --chmod=0555 /kaeso-updater /usr/local/bin/kaeso-updater
COPY --from=compose --chmod=0555 /docker-compose /usr/local/bin/docker-compose
COPY --from=compose /licenses/ /usr/share/doc/
COPY --from=build --chmod=0444 /doc/ /usr/share/doc/kaeso-updater/
COPY --from=build --chown=65532:65532 --chmod=0755 /dirs/ /
USER nonroot:nonroot
EXPOSE 8081
HEALTHCHECK --interval=10s --timeout=5s --start-period=10s --start-interval=1s --retries=3 CMD ["/usr/local/bin/kaeso-updater", "healthcheck"]
ENTRYPOINT ["/usr/local/bin/kaeso-updater"]
