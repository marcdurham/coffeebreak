#!/usr/bin/env bash
# One-time prep so ./deploy.sh can drive a remote host's Docker over SSH:
# lets the SSH user talk to the daemon without sudo, and puts `docker` on
# the non-interactive SSH PATH (snap installs it in /snap/bin, which isn't).
# Prompts for the remote sudo password. Safe to re-run.
# Usage: ./scripts/setup-server.sh [user@host]   (default: marc@ovh.xf2.us)
set -euo pipefail

REMOTE="${1:-marc@ovh.xf2.us}"

ssh -t "$REMOTE" 'set -e
  command -v docker >/dev/null || [ -x /snap/bin/docker ] \
    || { echo "Docker is not installed on this host." >&2; exit 1; }
  sudo -v
  getent group docker >/dev/null || sudo groupadd --system docker
  sudo usermod -aG docker "$USER"
  if [ -x /snap/bin/docker ]; then
    sudo ln -sf /snap/bin/docker /usr/local/bin/docker
    # The docker snap only applies the docker group to its socket on start.
    sudo snap restart docker
  fi'

# Group membership applies to new SSH sessions, so check from a fresh one.
sleep 3
if ssh -o BatchMode=yes "$REMOTE" 'docker info >/dev/null 2>&1'; then
  echo "OK: $REMOTE can run docker over SSH."
else
  echo "Still can't reach docker as $REMOTE — check 'docker info' on the host." >&2
  exit 1
fi
