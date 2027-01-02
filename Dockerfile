# Builds the `charming-rpg` command, for `charming-rpg serve`. CHARMING_COMMIT says
# which commit it is, as .git is not sent to the build (see build.rs).
FROM rust:1.96-slim-bookworm@sha256:e18a79fc84dfcfc3ab5ba72290398a644c135c97eaa881447fddc354ee4701a3 AS builder

# What builds the page's modules, before the source is copied: it is fetched
# once and kept, not fetched and stored again at each change to the source
RUN rustup target add wasm32-unknown-unknown

WORKDIR /app
COPY . .

ARG CHARMING_COMMIT=
ARG CHARMING_CACHE=main
ENV CHARMING_COMMIT=${CHARMING_COMMIT}

RUN --mount=type=cache,id=registry-${CHARMING_CACHE},target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,id=target-${CHARMING_CACHE},target=/app/target,sharing=locked \
    scripts/build-module.sh && \
    cargo build --release --locked -p charming-rpg-cli && \
    cp /app/target/release/charming-rpg /usr/local/bin/charming-rpg

# The command alone, for a release, with the licences of what is in it: built
# only when asked for, by scripts/build-command.sh
FROM builder AS licences
RUN --mount=type=cache,id=registry-${CHARMING_CACHE},target=/usr/local/cargo/registry,sharing=locked \
    scripts/third-party-licences.sh /THIRD-PARTY-LICENSES

FROM scratch AS command
COPY --from=builder /usr/local/bin/charming-rpg /
COPY --from=licences /THIRD-PARTY-LICENSES /
COPY LICENSE-MIT LICENSE-CC-BY /

# The server's image, which a build makes unless it is asked for another
FROM debian:bookworm-slim@sha256:7c7b2c966bc9ee8cedfeef67e0e279108992c77681fa595db4a9d65c06ccc587

RUN groupadd --system --gid 65532 charming && \
    useradd --system --uid 65532 --gid 65532 --no-create-home --home-dir /nonexistent charming && \
    mkdir -p /data/worlds && chown -R 65532:65532 /data

COPY --from=builder /usr/local/bin/charming-rpg /usr/local/bin/charming-rpg
COPY content /app/content

USER 65532:65532
ENTRYPOINT ["charming-rpg"]
CMD ["serve", "--content", "/app/content", "--worlds", "/data/worlds", "--listen", "0.0.0.0:7878"]
