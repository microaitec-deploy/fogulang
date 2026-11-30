# Fogu on Docker

`microaitec/fogu` — Fogu, a general-purpose programming language and runtime ("One language. From software to
hardware.": the Fogu Runtime and the FoguScript language) on Debian slim, for `linux/amd64`, `linux/arm64` and `linux/arm/v7` (Raspberry Pi 32-bit).
Docs: https://fogulang.microaitec.com

```sh
docker run --rm microaitec/fogu --version
docker run --rm -it microaitec/fogu                          # the REPL
docker run --rm -v "$PWD:/app" microaitec/fogu main.fg       # run a file of this folder
docker run --rm -v "$PWD:/app" microaitec/fogu test          # fogu test
docker run --rm -p 8080:8080 -v "$PWD:/app" microaitec/fogu server.fg
```

As a base image:

```dockerfile
FROM microaitec/fogu:0.8
COPY --chown=fogu . /app
RUN fogu install            # the dependencies of fogu.json (fogu add …)
CMD ["main.fg"]
```

Tags: `<version>` (`0.8.7`), `<major>.<minor>` (`0.8`, the newest patch) and `latest`.

- The entry point is `fogu` (through `tini`, so `docker stop` reaches
  `Fogu.signal.on("SIGTERM", …)`); the working folder is `/app`.
- It runs as the unprivileged user `fogu` (uid 1000); packages installed with `fogu add` go to
  `/home/fogu/.fogu`.
- `FOGU_SERVER` is https://fogulang.microaitec.com, where `fogu add <lib>` downloads libraries.
- `ca-certificates` and OpenSSL are included for HTTPS.

## Publishing (maintainers)

The image is built from the executables of a GitHub release — nothing is compiled in Docker — and
published by [`.github/workflows/docker.yml`](../.github/workflows/docker.yml):

- **On a `v*` tag**, when the *Release* workflow of that tag has finished and attached its files, it
  fetches `fogu`, `fogu-linux-arm64` and `fogu-linux-armv7`, checks them against `SHA256SUMS`, runs
  the amd64 image once (`--version` must be the tag, and a small program must print its result), then
  pushes the three platforms as `:<version>`, `:<major>.<minor>` and `:latest`, and updates the
  Docker Hub description from this file.
- **By hand** (Actions → *Docker image* → Run workflow) for a version already released; untick
  `latest` to push only the version tags.

Repository settings it needs (Settings → Secrets and variables → Actions):

| Name | Kind | Value |
| --- | --- | --- |
| `DOCKERHUB_USERNAME` | secret | the Docker Hub account that pushes |
| `DOCKERHUB_TOKEN` | secret | a Docker Hub access token of that account (Read & Write; *Admin* too to update the description) |
| `DOCKERHUB_IMAGE` | variable, optional | the repository, `microaitec/fogu` when not set |

Without the secrets the workflow stops before building, with a message.

A local build of a released version:

```sh
sh docker/fetch.sh 0.8.7                                    # docker/bin/fogu-{amd64,arm64,arm}
docker buildx build --build-arg VERSION=0.8.7 -t fogu:0.8.7 --load docker
docker run --rm fogu:0.8.7 --version
```
