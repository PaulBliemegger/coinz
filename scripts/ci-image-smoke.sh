#!/usr/bin/env bash
set -euo pipefail

# Run only against disposable images/data on a synthetic CI Docker daemon.
image=${1:?Usage: ci-image-smoke.sh IMAGE}
container="coinz-ci-${RANDOM}-${RANDOM}"

cleanup() {
  docker rm --force --volumes "$container" >/dev/null 2>&1 || true
}
trap cleanup EXIT

docker run --detach --name "$container" \
  --network none \
  --read-only --tmpfs /tmp \
  --cap-drop ALL --security-opt no-new-privileges:true \
  --mount type=volume,destination=/data \
  "$image" >/dev/null

wait_for_health() {
  for ((attempt = 0; attempt < 30; attempt++)); do
    state=$(docker inspect --format '{{.State.Status}}' "$container")
    if [[ "$state" != running ]]; then
      echo "Synthetic container stopped during startup." >&2
      docker logs "$container" >&2
      return 1
    fi
    if docker exec "$container" curl --fail --silent \
      http://127.0.0.1:3000/api/health >/dev/null; then
      return 0
    fi
    sleep 2
  done
  echo "Synthetic container did not become ready." >&2
  docker logs "$container" >&2
  return 1
}

stop_cleanly() {
  local exit_code
  # A restart alone hides the previous exit status, including a forced SIGKILL.
  time docker stop --timeout 5 "$container" >/dev/null
  exit_code=$(docker inspect --format '{{.State.ExitCode}}' "$container")
  if [[ "$exit_code" != 0 ]]; then
    echo "Expected a clean Docker stop, got exit code $exit_code." >&2
    docker logs "$container" >&2
    return 1
  fi
}

wait_for_health
docker exec "$container" curl --fail --silent \
  http://127.0.0.1:3000/ >/dev/null
printf '%s\n' 'synthetic-ci-password' \
  | docker exec --interactive "$container" /app/coinz \
    create-user synthetic-ci --password-stdin
# Only loopback inside the isolated container. A separate jar after restart
# proves a fresh login, independent of the original session or /tmp contents.
request() {
  local path=$1
  shift
  docker exec "$container" curl --fail --silent --show-error --max-time 10 \
    --cookie "$jar" --cookie-jar "$jar" "$@" "http://127.0.0.1:3000/api/$path"
}

login() {
  local token
  token=$(request session | jq -er .csrf_token)
  request login --header "X-CSRF-Token: $token" \
    --json '{"username":"synthetic-ci","password":"synthetic-ci-password"}' \
    | jq -er 'select(.user.username == "synthetic-ci") | .csrf_token'
}

jar=/tmp/before.cookies
csrf=$(login)
entry=$(request transactions --header "X-CSRF-Token: $csrf" \
  --json '{"amount":"12.34","kind":"expense","description":"Synthetic restart","date":"2026-03-07"}' \
  | jq -er .id)
stop_cleanly
# This volume has just one writer. Check cleanup before SQLite can recover on reopen.
docker run --rm --network none --read-only --volumes-from "$container:ro" \
  --entrypoint /bin/sh "$image" -ec '
    test -s /data/coinz.sqlite3
    test ! -e /data/coinz.sqlite3-wal
    test ! -e /data/coinz.sqlite3-shm
  '
docker start "$container" >/dev/null
wait_for_health
jar=/tmp/after.cookies
login >/dev/null
request 'entries?start=2026-03-07&end=2026-03-07' | jq -e --arg id "$entry" '
  (.entries | length) == 1 and .entries[0].id == $id and
  .entries[0].description == "Synthetic restart" and .entries[0].date == "2026-03-07" and
  .entries[0].amount_cents == "-1234" and .totals.net_cents == "-1234"
' >/dev/null
stop_cleanly
