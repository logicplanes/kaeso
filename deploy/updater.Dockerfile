# Docker Compose v5.6.1, Apache-2.0, run by the updater's compose runner; checksums from the release's checksums.txt.
FROM scratch AS compose-download
ADD --checksum=sha256:47737f4236e6d3ccea7291995203f8f018058783b4c3a9469119811a0b5db8c0 \
    https://github.com/docker/compose/releases/download/v5.6.1/docker-compose-linux-x86_64 /amd64/docker-compose
ADD --checksum=sha256:42cfa75f51ad0ccf290bad37899e0038a8c10a0069e85233ecc1d53e3ff1347d \
    https://github.com/docker/compose/releases/download/v5.6.1/docker-compose-linux-aarch64 /arm64/docker-compose
ADD --checksum=sha256:58d1e17ffe5109a7ae296caafcadfdbe6a7d176f0bc4ab01e12a689b0499d8bd \
    https://raw.githubusercontent.com/docker/compose/v5.6.1/LICENSE /licenses/docker-compose/LICENSE
ADD --checksum=sha256:b7dca0a6b01fa7365e4892877a6321179ee343d72ee87a96cfc222141b99a1e6 \
    https://raw.githubusercontent.com/docker/compose/v5.6.1/NOTICE /licenses/docker-compose/NOTICE

FROM rust:1.100.1-slim-trixie@sha256:391b75c3f92c9be38199a8c5b93a4e05394f1b33e288aac99f327706f918a578 AS chef
RUN cargo install cargo-chef --version 0.1.78 --locked \
 && rm -rf /usr/local/cargo/registry
WORKDIR /src
ENV SQLX_OFFLINE=true

# Picks the binary for the target architecture here rather than with a stage named by a variable,
# so every FROM names a pinned image or a stage.
FROM chef AS compose
ARG TARGETARCH
COPY --from=compose-download / /download/
RUN install -D -m 0555 "/download/${TARGETARCH}/docker-compose" /out/docker-compose \
 && cp -R /download/licenses /out/licenses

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
COPY --from=compose /out/docker-compose /usr/local/bin/docker-compose
COPY --from=compose /out/licenses/ /usr/share/doc/
COPY --from=build --chmod=0444 /doc/ /usr/share/doc/kaeso-updater/
COPY --from=build --chown=65532:65532 --chmod=0755 /dirs/ /
USER nonroot:nonroot
EXPOSE 8081
HEALTHCHECK --interval=10s --timeout=5s --start-period=10s --start-interval=1s --retries=3 CMD ["/usr/local/bin/kaeso-updater", "healthcheck"]
ENTRYPOINT ["/usr/local/bin/kaeso-updater"]
