# The build environment for Anthropic's OSS Scanner (https://github.com/anthropics/oss-scanner). The scanner builds
# this file with the repository as its context and then audits the image with no network, so every toolchain,
# dependency and database the tests need is installed here. threat_model.md says how to use the image.
FROM rust:1.100.1-slim-trixie@sha256:bdf548b9314415469f081d13981d641e7720fb716ca288af2006993cdf8fd819

ARG DEBIAN_FRONTEND=noninteractive
SHELL ["/bin/bash", "-o", "pipefail", "-c"]

RUN apt-get update \
    && apt-get install -y --no-install-recommends \
      build-essential ca-certificates clang cmake curl git gnupg jq lld pkg-config procps python3 python3-venv xz-utils \
    && curl -fsSL https://www.postgresql.org/media/keys/ACCC4CF8.asc | gpg --dearmor -o /usr/share/keyrings/pgdg.gpg \
    && echo "deb [signed-by=/usr/share/keyrings/pgdg.gpg] https://apt.postgresql.org/pub/repos/apt trixie-pgdg main" \
      > /etc/apt/sources.list.d/pgdg.list \
    && curl -fsSL https://packages.clickhouse.com/rpm/lts/repodata/repomd.xml.key | gpg --dearmor -o /usr/share/keyrings/clickhouse.gpg \
    && echo "deb [signed-by=/usr/share/keyrings/clickhouse.gpg] https://packages.clickhouse.com/deb stable main" \
      > /etc/apt/sources.list.d/clickhouse.list \
    && apt-get update \
    && apt-get install -y --no-install-recommends postgresql-18 clickhouse-server clickhouse-client valkey-server \
    && rm -rf /var/lib/apt/lists/* \
    && printf '%s' '<clickhouse><users><kaeso><password>kaeso</password><networks><ip>127.0.0.1</ip><ip>::1</ip></networks>' \
      '<profile>default</profile><quota>default</quota><access_management>1</access_management></kaeso></users></clickhouse>' \
      > /etc/clickhouse-server/users.d/kaeso.xml

ENV COREPACK_HOME=/usr/local/corepack \
    COREPACK_ENABLE_DOWNLOAD_PROMPT=0 \
    PATH=/usr/local/node/bin:$PATH \
    SQLX_OFFLINE=true \
    CARGO_INCREMENTAL=0 \
    CARGO_TERM_COLOR=never \
    RUSTUP_AUTO_INSTALL=0 \
    KAESO_TEST_POSTGRES_URL=postgres://kaeso:kaeso@127.0.0.1:5432/kaeso \
    KAESO_TEST_CLICKHOUSE_URL=http://kaeso:kaeso@127.0.0.1:8123 \
    KAESO_TEST_VALKEY_URL=redis://127.0.0.1:6379

# Full debug info makes the workspace's test binaries several times larger; line tables keep file and line in backtraces.
ENV CARGO_PROFILE_DEV_DEBUG=line-tables-only \
    CARGO_PROFILE_TEST_DEBUG=line-tables-only

COPY .node-version package.json /tmp/node/
# rust-toolchain.toml pins 1.101.0, with rustfmt, clippy and llvm-tools. The image above is still
# 1.100.1, and the first cargo command would otherwise download 1.101.0 into the compile layer.
# cargo install compiles cargo-nextest from source, about four minutes; the release binary is that version.
RUN rustup toolchain install 1.101.0 --profile minimal --component rustfmt,clippy,llvm-tools \
    && rustup default 1.101.0 \
    && rustup toolchain install nightly --profile minimal \
    && cargo install --locked cargo-fuzz --version 0.13.2 \
    && rm -rf "$CARGO_HOME/registry" \
    && arch="$(dpkg --print-architecture)" \
    && case "$arch" in \
         amd64) triple=x86_64-unknown-linux-gnu; sha=4168dffaa1d41dd9490c7027e4f59fe654d0a139cebcc96bf418d42c7c4b0e31 ;; \
         arm64) triple=aarch64-unknown-linux-gnu; sha=991bd6d0abb41769429936b95e3ae3f925e61a6098cc205d73aca3b1bffabe80 ;; \
         *) echo "no cargo-nextest release for $arch" >&2; exit 1 ;; \
       esac \
    && nextest="cargo-nextest-0.9.154-${triple}.tar.gz" \
    && curl -fsSL -o "/tmp/${nextest}" "https://github.com/nextest-rs/nextest/releases/download/cargo-nextest-0.9.154/${nextest}" \
    && echo "${sha}  /tmp/${nextest}" | sha256sum -c - \
    && tar -xzf "/tmp/${nextest}" -C /usr/local/cargo/bin cargo-nextest \
    && chmod +x /usr/local/cargo/bin/cargo-nextest \
    && rm "/tmp/${nextest}" \
    && cd /tmp/node \
    && version="$(cat .node-version)" \
    && file="node-v${version}-linux-$(dpkg --print-architecture | sed 's/amd64/x64/').tar.xz" \
    && curl -fsSLO "https://nodejs.org/dist/v${version}/${file}" \
    && curl -fsSL "https://nodejs.org/dist/v${version}/SHASUMS256.txt" | grep " ${file}\$" | sha256sum -c - \
    && mkdir -p /usr/local/node \
    && tar -xJf "$file" -C /usr/local/node --strip-components=1 \
    && corepack enable \
    && corepack install \
    && rm -rf /tmp/node

COPY . /src
WORKDIR /src

RUN pnpm install --frozen-lockfile \
    && python3 -m venv e2e/.venv \
    && e2e/.venv/bin/pip install --no-cache-dir --require-hashes -r e2e/requirements.txt

# Extracted crate sources and build-script output are recreated on the next compile, including offline
# from the registry cache. Leaving them in this layer is extra data the exporter has to write.
RUN cargo build --workspace --all-features --locked \
    && cargo nextest run --workspace --all-features --locked --no-run \
    && rm -rf target/debug/build target/debug/incremental target/debug/examples \
      "$CARGO_HOME/registry/src" "$CARGO_HOME/git/checkouts"

# The fuzz workspace builds with nightly and AddressSanitizer; a broken nightly must not stop the scan.
RUN cargo fetch --manifest-path fuzz/Cargo.toml --locked \
    && (cargo +nightly fuzz build --target "$(rustc -vV | sed -n 's/^host: //p')" \
      || echo "WARNING: the fuzz targets did not build") \
    && rm -rf "$CARGO_HOME/registry/src" "$CARGO_HOME/git/checkouts"

# The enrolment check gives this build 40 minutes, and writing the finished image out took about ten
# of them. Running the suite here used the minutes that export needs, so the check stopped the build
# while it was still unpacking. threat_model.md says how to run the suite in the image. Starting the
# databases is enough to know this image can.
RUN chmod +x .oss-scanner/services \
    && .oss-scanner/services start \
    && .oss-scanner/services stop \
    && rm -rf /var/lib/kaeso-test
