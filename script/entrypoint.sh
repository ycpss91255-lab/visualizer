#!/usr/bin/env bash
if [[ -f /opt/app/install/setup.bash ]]; then
  set +u
  # shellcheck disable=SC1091
  source /opt/app/install/setup.bash --
  set -u
fi
