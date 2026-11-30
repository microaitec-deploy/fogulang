#!/bin/sh
# Fetches the Linux executables of a Fogu release from GitHub into docker/bin/,
# under the names the Dockerfile reads (Docker's TARGETARCH), and checks them
# against the release's SHA256SUMS.
#
#   sh docker/fetch.sh 0.8.7            # or v0.8.7
#   REPO=owner/repo sh docker/fetch.sh 0.8.7
#
# Uses the GitHub CLI when it is there (GH_TOKEN in CI), else curl.
set -eu

VERSION=${1:?usage: sh docker/fetch.sh <version>}
VERSION=${VERSION#v}
REPO=${REPO:-microaitec-deploy/fogulang}
TAG="v$VERSION"
DIR=$(cd "$(dirname "$0")" && pwd)/bin
rm -rf "$DIR"
mkdir -p "$DIR"
cd "$DIR"

# release file -> name in docker/bin
set -- "fogu:fogu-amd64" "fogu-linux-arm64:fogu-arm64" "fogu-linux-armv7:fogu-arm"

fetch() {
    if command -v gh >/dev/null 2>&1 && [ -n "${GH_TOKEN:-}${GITHUB_TOKEN:-}" ]; then
        gh release download "$TAG" -R "$REPO" -p "$1" --clobber
    else
        curl -fsSL -o "$1" "https://github.com/$REPO/releases/download/$TAG/$1"
    fi
}

fetch SHA256SUMS
for pair in "$@"; do
    file=${pair%%:*}
    fetch "$file"
    # the line of this file in SHA256SUMS ("<sum>  <name>")
    want=$(awk -v f="$file" '$2 == f || $2 == "*" f { print $1 }' SHA256SUMS)
    [ -n "$want" ] || { echo "$file is not in the SHA256SUMS of $TAG"; exit 1; }
    got=$(sha256sum "$file" | awk '{ print $1 }')
    [ "$got" = "$want" ] || { echo "$file: checksum mismatch ($got, expected $want)"; exit 1; }
    mv "$file" "${pair#*:}"
    chmod 0755 "${pair#*:}"
done
rm -f SHA256SUMS
ls -l "$DIR"
