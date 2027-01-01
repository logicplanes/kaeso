FROM rust:1.100.1-slim-trixie@sha256:ad7ede69a91f2774ba938f9beeb7971568f056854f269b7be7b27cfb4d72062e AS chef
RUN cargo install cargo-chef --version 0.1.78 --locked \
 && rm -rf /usr/local/cargo/registry
WORKDIR /src
ENV SQLX_OFFLINE=true

# Empty: only a release's build brings a recorded profile, with --build-context profile=FOLDER and its SHA-256 as PGO.
FROM scratch AS profile

FROM chef AS plan
ARG PROFILE=release
ARG PGO=
COPY . .
RUN --mount=type=bind,from=profile,target=/profile deploy/gateway-profile.sh verify . \
 && deploy/gateway-profile.sh identity . > /gateway-profile.txt \
 && cargo chef prepare --recipe-path recipe.json

FROM chef AS build
ARG PROFILE=release
ARG PGO=
COPY deploy/gateway-profile.sh /usr/local/bin/gateway-profile
COPY --from=plan /src/recipe.json recipe.json
RUN --mount=type=bind,from=profile,target=/profile gateway-profile cargo chef cook --profile "${PROFILE}" --locked -p kaeso-instance --recipe-path recipe.json
COPY . .
RUN --mount=type=bind,from=profile,target=/profile gateway-profile cargo build --profile "${PROFILE}" --locked -p kaeso-instance \
 && gateway-profile check \
 && mkdir /bin-out /doc \
 && cp "target/${PROFILE}/kaeso-instance" /bin-out/kaeso-instance \
 && cargo metadata --format-version 1 --locked --filter-platform "$(rustc -vV | sed -n 's/^host: //p')" \
  | cargo run --quiet --profile "${PROFILE}" --locked -p kaeso-notices -- "Kaeso gateway: third-party notices" kaeso-instance > /doc/THIRD-PARTY-NOTICES.txt \
 && cp LICENSE NOTICE.md crates/kaeso-server/assets/LICENSE-Inter.txt /doc/ \
 && mkdir -p /state/kaeso/spool \
 && rm -rf target

FROM chef AS mock-build
ARG PROFILE=release
COPY --from=plan /src/recipe.json recipe.json
RUN cargo chef cook --profile "${PROFILE}" --locked -p kaeso-testkit --bin kaeso-testkit --recipe-path recipe.json
COPY . .
RUN cargo build --profile "${PROFILE}" --locked -p kaeso-testkit --bin kaeso-testkit \
 && cp "target/${PROFILE}/kaeso-testkit" /kaeso-testkit \
 && rm -rf target

FROM gcr.io/distroless/cc-debian13:nonroot@sha256:147226966a55b5d45e282d5c504872f2b0abcc2ef2a3a7eba44f8e175f872bdd AS mock
COPY --from=mock-build --chmod=0555 /kaeso-testkit /usr/local/bin/kaeso-testkit
COPY --from=mock-build --chmod=0555 /src/crates/kaeso-codecs/fixtures /fixtures
USER nonroot:nonroot
ENV KAESO_KPP_FIXTURES=/fixtures
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/kaeso-testkit", "mock-provider", "0.0.0.0:8080"]

FROM chef AS bench-build
COPY --from=plan /src/recipe.json recipe.json
RUN cargo chef cook --release --locked -p kaeso-bench --no-default-features --recipe-path recipe.json
COPY . .
RUN cargo build --release --locked -p kaeso-bench --no-default-features \
 && cp target/release/kaeso-bench /kaeso-bench \
 && rm -rf target

FROM chef AS bench
RUN rustup component add llvm-tools
COPY --from=bench-build --chmod=0555 /kaeso-bench /usr/local/bin/kaeso-bench
COPY --from=bench-build --chmod=0555 /src/crates/kaeso-codecs/fixtures /fixtures
ENV KAESO_KPP_FIXTURES=/fixtures
ENTRYPOINT ["/usr/local/bin/kaeso-bench"]

# Built with PGO=record, it runs the gateway through its recording; scripts/record-gateway-profile.sh starts it.
FROM bench AS recorder
COPY --chmod=0555 deploy/gateway-profile.sh /usr/local/bin/gateway-profile
COPY --from=build --chmod=0555 /bin-out/ /usr/local/bin/
COPY --from=plan --chmod=0444 /gateway-profile.txt /usr/local/share/gateway-profile.txt
ENTRYPOINT ["/usr/local/bin/gateway-profile", "record"]

FROM gcr.io/distroless/cc-debian13:nonroot@sha256:147226966a55b5d45e282d5c504872f2b0abcc2ef2a3a7eba44f8e175f872bdd AS gateway
ARG VERSION=dev
LABEL org.opencontainers.image.title="Kaeso gateway" \
      org.opencontainers.image.description="The Kaeso gateway: one OpenAI-, Anthropic-, Gemini- and ElevenLabs-compatible API in front of every provider, with keys, alias routes, budgets, guardrails, request logs and an MCP portal under your control." \
      org.opencontainers.image.version="${VERSION}" \
      org.opencontainers.image.source="https://github.com/logicplanes/kaeso" \
      org.opencontainers.image.url="https://kaeso.app" \
      org.opencontainers.image.documentation="https://docs.kaeso.app" \
      org.opencontainers.image.licenses="MIT AND OFL-1.1" \
      app.kaeso.hands-over="600"
COPY --from=build --chmod=0555 /bin-out/ /usr/local/bin/
COPY --from=build --chmod=0444 /doc/ /usr/share/doc/kaeso-gateway/
# The usage spool's folder, the gateway's own, so a volume mounted on it starts out writable.
COPY --from=build --chown=65532:65532 --chmod=0700 /state/ /var/lib/
USER nonroot:nonroot
# Inside the container the metrics listen on every interface, so a port published to the
# host's loopback reaches them; Compose publishes 9100 nowhere and Caddy never routes it.
ENV KAESO_LISTEN=0.0.0.0:8080 KAESO_METRICS_LISTEN=0.0.0.0:9100
EXPOSE 8080 9100
HEALTHCHECK --interval=10s --timeout=5s --start-period=30s --start-interval=1s --retries=3 CMD ["/usr/local/bin/kaeso-instance", "healthcheck"]
ENTRYPOINT ["/usr/local/bin/kaeso-instance"]
CMD ["serve"]
