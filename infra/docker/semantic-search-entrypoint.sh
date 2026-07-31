#!/bin/sh
set -e

case "${SERVICE_ROLE:-api}" in
  api)
    exec uvicorn app.main:app --host "${HOST:-0.0.0.0}" --port "${PORT:-8001}"
    ;;
  sync)
    exec python -m app.sync
    ;;
  *)
    echo "Unknown SERVICE_ROLE '${SERVICE_ROLE}', expected 'api' or 'sync'" >&2
    exit 1
    ;;
esac
