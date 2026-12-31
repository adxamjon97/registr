# syntax=docker/dockerfile:1
# The server of Registr (`registr http`, `registr jobs`) without the window. docs/ornatish.md tells how to use it, compose.yaml is an example.
#   docker build -t registr .                       from the sources
#   docker build -t registr --target ready .        from programs that are built already: ready/amd64/registr, ready/arm64/registr, with THIRD-PARTY.txt beside
# Debian: the least processor time and memory. Dockerfile.small makes an image of a third of the size; the numbers of both are in docs/ornatish.md.
FROM --platform=$BUILDPLATFORM buildpack-deps:trixie-curl AS files
# what the program asks of a system besides its libraries: certificates and a user. Nothing here depends on the processor, so other processors need no emulator
RUN install -d -m 755 /out/etc/ssl/certs && cp /etc/ssl/certs/ca-certificates.crt /out/etc/ssl/certs/ \
 && install -d -m 750 -o 10001 -g 10001 /out/data \
 && { cat /etc/passwd; echo 'registr:x:10001:10001::/data:/usr/sbin/nologin'; } > /out/etc/passwd && { cat /etc/group; echo 'registr:x:10001:'; } > /out/etc/group

FROM debian:trixie-slim AS base
COPY --from=files /out/ /
# numbers, so that kubernetes sees it is not root
USER 10001:10001
WORKDIR /data
VOLUME /data
ENV HOME=/data TMPDIR=/tmp LANG=C.UTF-8
EXPOSE 8080
STOPSIGNAL SIGTERM
HEALTHCHECK --interval=30s --timeout=10s --start-period=60s CMD ["registr", "health"]
ENTRYPOINT ["registr"]
# the configuration is mounted into /conf, the base lives in the volume
CMD ["http", "/conf", "/data/registr.db", "0.0.0.0:8080"]

FROM base AS ready
ARG TARGETARCH
COPY --chmod=755 ready/${TARGETARCH}/registr /usr/local/bin/registr
COPY LICENSE-MIT LICENSE-APACHE ready/${TARGETARCH}/THIRD-PARTY.txt /usr/share/licenses/registr/

FROM rust:1-trixie AS build
WORKDIR /src
COPY . .
ENV CARGO_PROFILE_RELEASE_STRIP=true
RUN --mount=type=cache,target=/usr/local/cargo/registry --mount=type=cache,target=/src/target cargo build --release --locked --features postgres \
 && cp target/release/registr /registr && python3 packaging/third-party.py "$(rustc -vV | sed -n 's/^host: //p')" Cargo.toml > /THIRD-PARTY.txt

FROM base
COPY --from=build /registr /usr/local/bin/registr
COPY LICENSE-MIT LICENSE-APACHE /usr/share/licenses/registr/
COPY --from=build /THIRD-PARTY.txt /usr/share/licenses/registr/
