# Linux build image for tools/package/build-linux.sh. Ubuntu 22.04 (glibc 2.35), like the GitHub runner the Linux
# installers used to come from: an AppImage only runs on systems with a glibc at least as new as the one it was built
# against, so building on a rolling distro would lock out most players.
FROM ubuntu:22.04

ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends \
        build-essential curl ca-certificates file git pkg-config xz-utils \
        libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev libssl-dev patchelf rpm \
    && rm -rf /var/lib/apt/lists/*

# Node runs the Tauri CLI of the repository's node_modules (its native part needs glibc 2.28).
RUN base=https://nodejs.org/dist/latest-v22.x \
    && name=$(curl -fsSL "$base/SHASUMS256.txt" | awk '/linux-x64\.tar\.xz$/ {print $2}') \
    && curl -fsSL "$base/$name" -o /tmp/node.tar.xz \
    && curl -fsSL "$base/SHASUMS256.txt" | awk -v n="$name" '$2 == n {print $1 "  /tmp/node.tar.xz"}' | sha256sum -c - \
    && tar -xJf /tmp/node.tar.xz -C /usr/local --strip-components=1 && rm /tmp/node.tar.xz

# Rust toolchain, read-only for the build user; the crates cache (CARGO_HOME) is a mounted folder.
ENV RUSTUP_HOME=/usr/local/rustup PATH=/usr/local/rustup-bin:$PATH
RUN curl -fsSL https://sh.rustup.rs | CARGO_HOME=/usr/local/rustup-cargo sh -s -- -y --profile minimal --no-modify-path \
    && mkdir -p /usr/local/rustup-bin && ln -s /usr/local/rustup-cargo/bin/* /usr/local/rustup-bin/ \
    && chmod -R a+rX /usr/local/rustup /usr/local/rustup-cargo
