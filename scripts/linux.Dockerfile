# Linux build and test environment for SoundStarter (used locally and mirrors CI).
#
#   docker build -t soundstarter-linux -f scripts/linux.Dockerfile scripts
#   docker run --rm -v "$PWD:/work" -v soundstarter-target:/work/target soundstarter-linux \
#       cargo test --workspace
FROM rust:1.95-bookworm

RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        libasound2-dev \
        libayatana-appindicator3-dev \
        libpulse-dev \
        librsvg2-dev \
        libssl-dev \
        libwebkit2gtk-4.1-dev \
        libxdo-dev \
        pkg-config \
    && rm -rf /var/lib/apt/lists/*

RUN rustup component add clippy rustfmt

WORKDIR /work
