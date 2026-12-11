#!/usr/bin/env bash
set -euo pipefail
# shellcheck source=script/local/_compose.sh
source "$(dirname "${BASH_SOURCE[0]}")/_compose.sh"
cd "${repo_root}"

./script/build.sh devel
env_opts=()
for v in $(compgen -e | grep '^VIZ_'); do
  env_opts+=(-e "${v}")
done
rs_compose_run devel rw "${env_opts[@]}" -- \
  'exec cargo run -p visualizer_core --example demo'
