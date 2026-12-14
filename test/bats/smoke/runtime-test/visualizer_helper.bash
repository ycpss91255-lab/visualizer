VIZ_SETUP="${VIZ_SETUP:-/opt/app/install/setup.bash}"

viz_setup() {
  # shellcheck disable=SC1090
  source "/opt/ros/${ROS_DISTRO}/setup.bash"
  # shellcheck disable=SC1090
  [[ ! -f "${VIZ_SETUP}" ]] || source "${VIZ_SETUP}"
  export ROS_LOCALHOST_ONLY=1
  export ROS_DOMAIN_ID=$((150 + BATS_TEST_NUMBER))
  export ROS_NODE_READY_DIR="${BATS_TEST_TMPDIR}/ready"
  NODE_LOG="${BATS_TEST_TMPDIR}/node.log"
  NODE_PID=""
}

viz_teardown() {
  [[ -n "${NODE_PID}" ]] || return 0
  kill -INT -- "-${NODE_PID}" 2>/dev/null || kill -INT "${NODE_PID}" 2>/dev/null || true
  for _ in $(seq 1 20); do
    kill -0 "${NODE_PID}" 2>/dev/null || break
    sleep 0.5
  done
  kill -KILL -- "-${NODE_PID}" 2>/dev/null || kill -KILL "${NODE_PID}" 2>/dev/null || true
  wait 2>/dev/null || true
}

viz_share() {
  timeout --kill-after=5 60 ros2 pkg prefix --share node_ros 2>/dev/null ||
    { echo "node_ros is not installed (VIZ_SETUP=${VIZ_SETUP})"; return 1; }
}

start_node() {
  setsid timeout --signal=INT --kill-after=5 120 "$@" >"${NODE_LOG}" 2>&1 3>&- &
  NODE_PID=$!
}

port_open() {
  (exec 3<>"/dev/tcp/127.0.0.1/$1") 2>/dev/null
}

wait_ports() {
  local p all
  for _ in $(seq 1 60); do
    if ! kill -0 "${NODE_PID}" 2>/dev/null; then
      echo "node exited early"
      cat "${NODE_LOG}"
      return 1
    fi
    all=1
    for p in "$@"; do port_open "${p}" || all=0; done
    [[ "${all}" -eq 0 ]] || return 0
    sleep 1
  done
  for p in "$@"; do port_open "${p}" || echo "port ${p} is not open"; done
  cat "${NODE_LOG}"
  return 1
}
