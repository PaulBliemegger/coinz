#!/usr/bin/env bash
set -euo pipefail

ref=${1:?Usage: ci-image-push.sh IMAGE}
# Retry the exact image that passed the smoke test. Never rebuild between attempts.
for delay in 10 30 0; do
  if output=$(docker push "$ref" 2>&1); then
    printf '%s\n' "$output"
    exit 0
  else
    status=$?
  fi
  printf '%s\n' "$output" >&2
  if [[ $delay == 0 || ${output,,} != *"unknown blob"* ]]; then
    exit "$status"
  fi
  echo "Registry reported unknown blob. Retrying $ref in ${delay}s." >&2
  sleep "$delay"
done
