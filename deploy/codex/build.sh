#!/bin/sh
# Builds the Codex sandbox image from the codex binary installed on this machine, and makes
# the Docker network it runs on (internal: no route out but graph-web's sandbox port).
#
#   deploy/codex/build.sh                 # the codex on PATH
#   CODEX_BIN=/path/to/codex deploy/codex/build.sh
set -eu
here=$(cd "$(dirname "$0")" && pwd)
codex=$(readlink -f "${CODEX_BIN:-$(command -v codex)}")
version=$("$codex" --version | awk '{print $NF}')
network=${NEWLANG_CODEX_NETWORK:-newlang-codex}
subnet=${NEWLANG_CODEX_SUBNET:-172.31.240.0/24}
gateway=${NEWLANG_CODEX_GATEWAY:-172.31.240.1}

ctx=$(mktemp -d)
trap 'rm -rf "$ctx"' EXIT
cp "$here/Dockerfile" "$ctx/Dockerfile"
cp "$codex" "$ctx/codex"
# the code-mode host lives next to the codex binary
cp "$(dirname "$codex")/codex-code-mode-host" "$ctx/codex-code-mode-host"
DOCKER_BUILDKIT=0 docker build --memory 2g -t "newlang-codex:$version" -t newlang-codex:latest "$ctx" ||
  docker build -t "newlang-codex:$version" -t newlang-codex:latest "$ctx"
echo "built newlang-codex:$version"

if ! docker network inspect "$network" >/dev/null 2>&1; then
  docker network create --internal --subnet "$subnet" --gateway "$gateway" \
    -o com.docker.network.bridge.name=nl-codex0 "$network"
  echo "made the network $network ($subnet, graph-web listens on $gateway)"
fi
