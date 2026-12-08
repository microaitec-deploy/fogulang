#!/bin/sh
# Database tests that need a server, on the three engines like tests/spec.rs.
#   sh tests/db/run.sh [path/to/fogu]
# Starts PostgreSQL in Docker on port 55432 unless FOGU_PG_URL names a server.
set -e
cd "$(dirname "$0")/../.."
FOGU=${1:-target/release/fogu}
if [ -z "$FOGU_PG_URL" ]; then
  if ! docker ps --format '{{.Names}}' | grep -qx fogu-pg-test; then
    docker run -d --rm --name fogu-pg-test -e POSTGRES_USER=fogu -e POSTGRES_PASSWORD=fogu \
      -e POSTGRES_DB=fogu -p 55432:5432 postgres:16-alpine >/dev/null
    until docker exec fogu-pg-test pg_isready -U fogu >/dev/null 2>&1; do sleep 1; done
  fi
  export FOGU_PG_URL=postgres://fogu:fogu@127.0.0.1:55432/fogu
fi
fail=0
for t in tests/db/*.fg; do
  case "$(basename "$t")" in _*) continue ;; esac   # helpers (restart.sh runs _restart_load.fg)
  want="${t%.fg}.out"
  for mode in "--no-jit" "" "--engine=vm"; do
    got=$(FOGU_JIT_CALLS=1 FOGU_JIT_LOOPS=1 "$FOGU" $mode "$t" 2>&1 | tr -d '\r')
    if [ "$got" = "$(tr -d '\r' < "$want")" ]; then
      echo "ok   $t $mode"
    else
      echo "FAIL $t $mode"; echo "$got" | diff "$want" - | head -20; fail=1
    fi
  done
done
exit $fail
