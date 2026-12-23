#!/usr/bin/env bash
set -euo pipefail

# Exercise the CI shell without a daemon, registry credentials or real delays.
calls=$(mktemp)
trap 'rm -f "$calls"' EXIT
export calls
docker() {
  [[ $* == 'push example.invalid/coinz:tested' ]] || return 2
  echo push >> "$calls"
  if (( $(grep -c '^push$' "$calls") <= failures )); then
    echo "$message" >&2
    return 17
  fi
}
sleep() { echo "$1" >> "$calls"; }
export -f docker sleep

check_push() {
  local status=0
  : > "$calls"
  failures=$1 message=$2 bash scripts/ci-image-push.sh example.invalid/coinz:tested \
    > /dev/null 2>&1 || status=$?
  [[ $status == "$3" && $(paste -sd, "$calls") == "$4" ]] || {
    echo "Unexpected push result for $2 ($1 failures): status $status, calls $(paste -sd, "$calls")" >&2
    exit 1
  }
}

check_push 0 none 0 push
check_push 2 'unknown blob' 0 push,10,push,30,push
check_push 3 'unknown blob' 17 push,10,push,30,push
check_push 1 'denied' 17 push
