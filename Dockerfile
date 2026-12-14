# ComicsCache server image (no window). Multi-arch:
#   docker buildx build --platform linux/amd64,linux/arm64 -t comicscache:latest .
FROM rust:1-bookworm AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY i18n ./i18n
COPY assets ./assets
RUN cargo build --release --no-default-features && strip target/release/comicscache

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates tzdata \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 1000 --home /config comicscache
COPY --from=build /src/target/release/comicscache /usr/local/bin/comicscache
COPY assets/FONT-LICENSES.txt /usr/share/doc/comicscache/FONT-LICENSES.txt
ENV COMICSCACHE_DATA=/config
VOLUME ["/config"]
EXPOSE 8585 4240
USER comicscache
HEALTHCHECK --interval=60s --timeout=5s CMD ["/bin/sh", "-c", "exec 3<>/dev/tcp/127.0.0.1/8585 && printf 'GET /health HTTP/1.0\r\n\r\n' >&3 && grep -q ok <&3"]
ENTRYPOINT ["comicscache", "--server-only"]
