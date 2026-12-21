# Cross-compiles the Windows app from Linux. Used by build.ps1.
FROM rust:1-slim-bookworm
RUN apt-get update \
 && apt-get install -y --no-install-recommends gcc-mingw-w64-x86-64 nsis pkg-config libfontconfig-dev \
 && rm -rf /var/lib/apt/lists/* \
 && rustup target add x86_64-pc-windows-gnu
ENV CARGO_TARGET_DIR=/target
WORKDIR /src
