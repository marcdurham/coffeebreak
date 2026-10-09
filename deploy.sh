#!/usr/bin/env bash
# Deploy the app stack to a remote Ubuntu/Docker host over SSH, using a
# docker context so the build runs on the remote daemon. See DEPLOY.md.
# Usage: ./deploy.sh [user@host]   (default: marc@ovh.xf2.us)
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")"

REMOTE="${1:-marc@ovh.xf2.us}"
# One context per target, so deploying to a new host can never silently
# reuse a context that points somewhere else.
CONTEXT_NAME="coffeebreaks-${REMOTE//[@.]/-}"
ENDPOINT="ssh://$REMOTE"

[[ -f .env ]] || { echo "Missing .env — copy .env.example and fill it in." >&2; exit 1; }

current=$(docker context inspect "$CONTEXT_NAME" \
  --format '{{.Endpoints.docker.Host}}' 2>/dev/null || true)
if [[ -z "$current" ]]; then
  docker context create "$CONTEXT_NAME" --docker "host=$ENDPOINT" >/dev/null
elif [[ "$current" != "$ENDPOINT" ]]; then
  echo "Context $CONTEXT_NAME points at $current, not $ENDPOINT." >&2
  exit 1
fi

if ! ssh -o BatchMode=yes "$REMOTE" 'docker info >/dev/null 2>&1'; then
  echo "Can't reach the Docker daemon as $REMOTE over SSH." >&2
  echo "Run the one-time setup first: ./scripts/setup-server.sh $REMOTE" >&2
  exit 1
fi

COMPOSE=(docker --context "$CONTEXT_NAME" compose
  -f docker-compose.yml -f docker-compose.prod.yml
  --profile app --env-file .env)

echo "Deploying $(git rev-parse --short HEAD) to $REMOTE (context $CONTEXT_NAME)"
"${COMPOSE[@]}" up --build -d
"${COMPOSE[@]}" ps
