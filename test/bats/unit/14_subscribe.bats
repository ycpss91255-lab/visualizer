#!/usr/bin/env bats

FRAME_TOPIC=/t/visualizer/input/frame
FRAME_TYPE=vision_interfaces/msg/Frame

setup_file() {
  load test_helper
  load node_helper
  rs_node_build_once
}

setup() {
  load test_helper
  load node_helper
  node_setup 190
  READY_BIN="${NODE_WS}/install/node_ros/lib/node_ros/node_ready"
  export ROS_NODE_READY_DIR="${BATS_TEST_TMPDIR}/ready"
  mkdir -p "${ROS_NODE_READY_DIR}"
  RECORD_DIR="${BATS_TEST_TMPDIR}/record"
  mkdir -p "${RECORD_DIR}"
}

teardown() {
  node_teardown
}

alive() {
  local st
  st="$(ps -o stat= -p "$1" 2>/dev/null)"
  [[ -n "${st}" && "${st}" != Z* ]]
}

node_proc_pid() {
  pgrep -f -- '/lib/node_ros/visualizer( |$)' | head -n 1
}

start_recording_node() {
  start_run --params-file "$(repo_params)" \
    -p record.enabled:=true \
    -p "record.dir:=${RECORD_DIR}" \
    -p serve.web_port:=19190 \
    -p serve.grpc_port:=19191
}

wait_ready() {
  for _ in $(seq 1 30); do
    alive "${NODE_PID}" || { echo "node exited early"; dump_node_log; return 1; }
    timeout --kill-after=5 10 "${READY_BIN}" /t/visualizer >/dev/null 2>&1 && return 0
    sleep 1
  done
  echo "node_ready /t/visualizer did not return 0 within 30 s"
  dump_node_log
  return 1
}

frame_yaml() {
  local request="$1" encoding="$2" step="$3" data="$4"
  printf '{header: {request_id: %s, stamp: {sec: 1, nanosec: 0}, frame_id: cam}, color: {height: 1, width: 2, encoding: %s, is_bigendian: 0, step: %s, data: %s}}' \
    "${request}" "${encoding}" "${step}" "${data}"
}

pub_frame() {
  run timeout --signal=INT --kill-after=5 30 \
    ros2 topic pub --once -w 1 "${FRAME_TOPIC}" "${FRAME_TYPE}" "$1"
  echo "ros2 topic pub: exit=${status}"
  tail -n 3 <<<"${output}"
  [ "${status}" -eq 0 ] || { echo "no subscriber took the Frame on ${FRAME_TOPIC}"; return 1; }
}

still_alive_after() {
  sleep "$1"
  alive "${NODE_PID}" || { echo "node exited after $2"; dump_node_log; return 1; }
}

stop_node() {
  local pid
  pid="$(node_proc_pid)"
  [[ -n "${pid}" ]] || { echo "no visualizer process"; dump_node_log; return 1; }
  kill -INT "${pid}"
  for _ in $(seq 1 30); do
    kill -0 "${pid}" 2>/dev/null || return 0
    sleep 0.5
  done
  echo "visualizer did not exit within 15 s of SIGINT"
  dump_node_log
  return 1
}

subscription_count() {
  timeout --kill-after=2 10 ros2 topic info --no-daemon --spin-time 2 "$1" 2>/dev/null |
    sed -n 's/^Subscription count: \([0-9]*\)$/\1/p'
}

wait_subscribed() {
  local topic="$1" count="" deadline=$((SECONDS + 30))
  while ((SECONDS < deadline)); do
    count="$(subscription_count "${topic}")"
    [[ -n "${count}" && "${count}" -ge 1 ]] && { echo "${topic}: ${count} subscription(s)"; return 0; }
    sleep 1
  done
  echo "${topic}: subscription count [${count}], want >= 1"
  return 1
}

@test "recording on: Frame in, bad encoding warned and skipped, .rrd written on SIGINT" {
  require_build
  start_recording_node
  wait_ready || return 1

  pub_frame "$(frame_yaml r1 rgb8 6 '[255, 0, 0, 0, 255, 0]')" || { dump_node_log; return 1; }
  still_alive_after 2 "a valid Frame" || return 1

  pub_frame "$(frame_yaml r2 16UC1 4 '[0, 0, 0, 0]')" || { dump_node_log; return 1; }
  still_alive_after 2 "a Frame with encoding 16UC1" || return 1
  grep -E '\[WARN\]' "${NODE_LOG}" | grep -qF 16UC1 ||
    { echo "no warning naming encoding 16UC1"; dump_node_log; return 1; }

  stop_node || return 1
  local files=()
  mapfile -t files < <(find "${RECORD_DIR}" -maxdepth 1 -name 'visualizer-*.rrd')
  echo "recordings: ${files[*]}"
  [ "${#files[@]}" -eq 1 ] || { echo "want one visualizer-*.rrd in ${RECORD_DIR}"; ls -la "${RECORD_DIR}"; dump_node_log; return 1; }
  [ -s "${files[0]}" ] || { echo "empty recording ${files[0]}"; return 1; }
}

@test "every ~/input/<port> has at least one subscription" {
  require_build
  start_recording_node
  wait_ready || return 1
  local port
  for port in "${PORTS[@]}"; do
    wait_subscribed "/t/visualizer/input/${port}" || { dump_node_log; return 1; }
  done
}

@test "self-check: subscription_count reads the count from ros2 topic info" {
  local got fake_bin="${BATS_TEST_TMPDIR}/fake_bin"
  mkdir -p "${fake_bin}"
  printf '%s\n' '#!/usr/bin/env bash' \
    "printf 'Type: x/msg/Y\\nPublisher count: 0\\nSubscription count: 3\\n'" >"${fake_bin}/ros2"
  chmod +x "${fake_bin}/ros2"
  got="$(PATH="${fake_bin}:${PATH}" subscription_count /a)"
  echo "got=[${got}]"
  [ "${got}" = "3" ]
}

@test "self-check: frame_yaml fills request, encoding, step and data" {
  local got
  got="$(frame_yaml r9 mono8 2 '[1, 2]')"
  echo "${got}"
  [[ "${got}" == *"request_id: r9"* ]]
  [[ "${got}" == *"encoding: mono8"* ]]
  [[ "${got}" == *"step: 2,"* ]]
  [[ "${got}" == *"data: [1, 2]}}" ]]
}
