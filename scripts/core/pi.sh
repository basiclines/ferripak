#!/bin/bash
# SSH, sync and run native Linux ARM64 release checks on the Raspberry Pi.
set -euo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)
env_file=${FERRIPAK_PI_ENV:-"$root/.env"}
if [[ -f $env_file ]]; then
  set -a
  source "$env_file"
  set +a
fi

host=${PI_SSH_HOST:-}
key=${PI_SSH_KEY:-}
known_hosts=${PI_KNOWN_HOSTS:-}
checkout=${PI_CHECKOUT:-/home/basiclines/ferripak}

if [[ -z $host ]]; then
  echo "Set PI_SSH_HOST in $env_file" >&2
  exit 2
fi

ssh_args=(-o BatchMode=yes -o ConnectTimeout=10)
if [[ -n $key ]]; then
  ssh_args+=(-o IdentitiesOnly=yes -i "$key")
fi
if [[ -n $known_hosts ]]; then
  ssh_args+=(-o StrictHostKeyChecking=yes -o "UserKnownHostsFile=$known_hosts")
else
  ssh_args+=(-o StrictHostKeyChecking=accept-new)
fi

sync_source() {
  rsync -az --delete \
    --exclude='.git/' --exclude='.build/' --exclude='target/' --exclude='dist/' \
    --exclude='games/target/' --exclude='.env' \
    -e "ssh ${ssh_args[*]}" \
    "$root/" "$host:$checkout/"
}

remote() {
  ssh "${ssh_args[@]}" "$host" "$@"
}

case ${1:-} in
  ssh)
    exec ssh "${ssh_args[@]}" "$host"
    ;;
  sync)
    sync_source
    ;;
  build)
    sync_source
    remote "set -e; cd '$checkout'; source ~/.cargo/env; JOBS=2 scripts/core/build.sh; JOBS=2 scripts/core/check.sh"
    ;;
  *)
    echo "Usage: scripts/core/pi.sh {ssh|sync|build}" >&2
    exit 2
    ;;
esac
