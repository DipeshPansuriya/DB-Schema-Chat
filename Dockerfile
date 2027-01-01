# syntax of this file: plain Dockerfile, no frontend download. Build: see deploy/README.md.
# The build stage runs natively on the builder and cross-compiles to x86_64 (an emulated Rust build needs
# far more time and memory).
FROM --platform=$BUILDPLATFORM rust:1.100-slim-trixie@sha256:ad7ede69a91f2774ba938f9beeb7971568f056854f269b7be7b27cfb4d72062e AS build
RUN apt-get update \
 && apt-get install -y --no-install-recommends gcc-x86-64-linux-gnu g++-x86-64-linux-gnu libc6-dev-amd64-cross \
 && rm -rf /var/lib/apt/lists/* \
 && rustup target add x86_64-unknown-linux-gnu
ENV CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=x86_64-linux-gnu-gcc \
    CC_x86_64_unknown_linux_gnu=x86_64-linux-gnu-gcc \
    CXX_x86_64_unknown_linux_gnu=x86_64-linux-gnu-g++ \
    AR_x86_64_unknown_linux_gnu=x86_64-linux-gnu-ar \
    CARGO_BUILD_JOBS=2
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates crates
RUN cargo fetch --locked --target x86_64-unknown-linux-gnu
COPY web web
# The files of the sample workspace, which are built into the program.
COPY samples/shop/description.md samples/shop/dictionary.csv samples/shop/
COPY samples/schema-only/shop-postgres.schema.sql samples/schema-only/
RUN cargo build --release --locked -p dbsc-app --target x86_64-unknown-linux-gnu
# The folders of the one volume, with their owners. The app's is private to user 10001.
RUN install -d -m 0755 /out/data /out/data/seed \
 && install -d -m 0700 /out/data/app \
 && install -m 0755 target/x86_64-unknown-linux-gnu/release/dbsc-app /out/dbsc-app

FROM debian:trixie-slim@sha256:faa19aad47c2bab02ff384beff2e98af8a452d6a089015a639b502e123d48979
# No RUN here, so nothing is emulated.
ARG SEED=samples/hosted/seed.sql
ARG VERSION=0.1.0
ARG REVISION=unknown
LABEL org.opencontainers.image.source="https://github.com/DipeshPansuriya/DB-Schema-Chat" \
      org.opencontainers.image.version="$VERSION" \
      org.opencontainers.image.revision="$REVISION"
# Trusted roots: the app's TLS clients read the system's.
COPY --from=build /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/ca-certificates.crt
COPY --from=build /out/dbsc-app /usr/local/bin/dbsc-app
# The sample data, copied into the volume by the one-shot service of the compose. Straight into an existing
# folder: --chmod would also apply to a folder made here, and leave it without its x bit.
COPY --chmod=0644 ${SEED} /usr/share/dbsc-seed.sql
COPY --from=build --chown=10001:10001 /out/data /data
USER 10001:10001
WORKDIR /data/app
ENV DataDir=/data/app
EXPOSE 5080
# No curl in the image: bash asks the route itself. In public mode 127.0.0.1 serves only this route.
HEALTHCHECK --interval=15s --timeout=5s --start-period=30s --retries=5 CMD ["bash", "-c", "exec 3<>/dev/tcp/127.0.0.1/5080; printf 'GET /health/ready HTTP/1.1\\r\\nHost: 127.0.0.1:5080\\r\\nConnection: close\\r\\n\\r\\n' >&3; head -n1 <&3 | grep -q ' 200 '"]
ENTRYPOINT ["/usr/local/bin/dbsc-app"]
