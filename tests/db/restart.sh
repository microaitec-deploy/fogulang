#!/bin/sh
# The pool across a real server restart: 20 tasks run statements while the
# PostgreSQL container restarts (fast shutdown, then start). Statements fail
# only while the server is down; afterwards every task is served again.
#   sh tests/db/restart.sh [path/to/fogu]
set -e
cd "$(dirname "$0")/../.."
FOGU=${1:-target/release/fogu}
docker ps --format '{{.Names}}' | grep -qx fogu-pg-test || { echo "start the server first: sh tests/db/run.sh"; exit 1; }
"$FOGU" tests/db/_restart_load.fg 20 &
P=$!
sleep 5
t=$(date +%s)
docker restart -t 1 fogu-pg-test >/dev/null
until docker exec fogu-pg-test pg_isready -U fogu >/dev/null 2>&1; do sleep 0.2; done
echo "server down and up again in about $(( $(date +%s) - t ))s (from 5s)"
wait $P
