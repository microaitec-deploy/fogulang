# syntax=docker/dockerfile:1.7
#
# The Fogu image on Docker Hub: the `fogu` executable of a GitHub release on
# Debian slim, for linux/amd64, linux/arm64 and linux/arm/v7 (Raspberry Pi).
# Nothing is compiled here: the executables come from the release, fetched and
# checked against its SHA256SUMS by fetch.sh. See README.md.
#
#   sh docker/fetch.sh 0.8.7                   # docker/bin/fogu-{amd64,arm64,arm}
#   docker buildx build --platform linux/amd64,linux/arm64,linux/arm/v7 \
#     --build-arg VERSION=0.8.7 -t microaitec/fogu:0.8.7 --push docker
#
# The build context is this folder. On a v* tag, .github/workflows/docker.yml
# does all of it after the release workflow.

FROM debian:bookworm-slim AS base
ARG DEBIAN_FRONTEND=noninteractive
# ca-certificates: HTTPS (fogu:http, fogu add); libssl3: OpenSSL for TLS;
# tini: forwards signals, so Fogu.signal handlers run on `docker stop`
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates libssl3 tini \
    && rm -rf /var/lib/apt/lists/*

FROM base AS fogu
ARG TARGETARCH
# bin/fogu-amd64, bin/fogu-arm64, bin/fogu-arm (armv7)
COPY bin/ /tmp/bin/
RUN install -m 0755 "/tmp/bin/fogu-${TARGETARCH}" /usr/local/bin/fogu \
    && rm -rf /tmp/bin \
    && fogu --version

FROM base
ARG VERSION=dev
LABEL org.opencontainers.image.title="Fogu" \
      org.opencontainers.image.description="Fogu: a general-purpose programming language and runtime. One language, from software to hardware." \
      org.opencontainers.image.version="${VERSION}" \
      org.opencontainers.image.url="https://fogulang.microaitec.com" \
      org.opencontainers.image.source="https://github.com/microaitec-deploy/fogulang" \
      org.opencontainers.image.licenses="MIT" \
      org.opencontainers.image.authors="Edmilson Soares"
COPY --from=fogu /usr/local/bin/fogu /usr/local/bin/fogu
# an unprivileged user; packages (fogu add) go to its FOGU_HOME
RUN useradd --create-home --uid 1000 fogu
USER fogu
ENV FOGU_HOME=/home/fogu/.fogu \
    FOGU_SERVER=https://fogulang.microaitec.com
WORKDIR /app
ENTRYPOINT ["/usr/bin/tini", "--", "fogu"]
# no arguments: the REPL; `docker run … image app.fg` runs a file of /app
CMD ["repl"]
