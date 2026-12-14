#!/usr/bin/env bats

READY_NAME=t.visualizer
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
  node_setup 222
  NODE_BIN="${NODE_WS}/install/node_ros/lib/node_ros/${NODE_NAME}"
  READY_BIN="${NODE_WS}/install/node_ros/lib/node_ros/node_ready"
  export ROS_NODE_READY_DIR="${BATS_TEST_TMPDIR}/ready"
  mkdir -p "${ROS_NODE_READY_DIR}"
  READY_FILE="${ROS_NODE_READY_DIR}/${READY_NAME}"
  RECORD_DIR="${BATS_TEST_TMPDIR}/record"
  mkdir -p "${RECORD_DIR}"
}

teardown() {
  node_teardown
}

node_proc_pid() {
  pgrep -f -- "^${NODE_BIN}( |\$)" | head -n 1
}

alive() {
  local st
  st="$(ps -o stat= -p "$1" 2>/dev/null)"
  [[ -n "${st}" && "${st}" != Z* ]]
}

group_alive() {
  ps -e -o pgid=,stat= | awk -v g="$1" '$1 == g && $2 !~ /^Z/ { found = 1 } END { exit !found }'
}

wait_ready() {
  for _ in $(seq 1 30); do
    alive "${NODE_PID}" || { echo "node exited early"; dump_node_log; return 1; }
    timeout --kill-after=5 10 "${READY_BIN}" "${NODE}" >/dev/null 2>&1 && return 0
    sleep 1
  done
  echo "node_ready ${NODE} did not return 0 within 30 s"
  dump_node_log
  return 1
}

wait_group_gone() {
  local pgid="$1" limit="$2"
  for _ in $(seq 1 $((limit * 10))); do
    group_alive "${pgid}" || return 0
    sleep 0.1
  done
  echo "group ${pgid} still running ${limit} s after the second SIGINT:"
  ps -e -o pid=,pgid=,stat=,args= | awk -v g="${pgid}" '$2 == g'
  return 1
}

pub_frame() {
  run timeout --signal=INT --kill-after=5 30 \
    ros2 topic pub --once -w 1 "${FRAME_TOPIC}" "${FRAME_TYPE}" \
    '{header: {request_id: r1, stamp: {sec: 1, nanosec: 0}, frame_id: cam}, color: {height: 1, width: 2, encoding: rgb8, is_bigendian: 0, step: 6, data: [255, 0, 0, 0, 255, 0]}}'
  echo "ros2 topic pub: exit=${status}"
  [ "${status}" -eq 0 ] || { echo "no subscriber took the Frame on ${FRAME_TOPIC}"; return 1; }
}

@test "recording on, two SIGINTs in quick succession: the node exits 0, deletes its ready file and flushes the .rrd" {
  require_build
  start_node "${NODE_BIN}" --ros-args -r __ns:=/t --params-file "$(repo_params)" \
    -p record.enabled:=true \
    -p "record.dir:=${RECORD_DIR}" \
    -p serve.web_port:=19222 \
    -p serve.grpc_port:=19223
  wait_ready || return 1
  pub_frame || { dump_node_log; return 1; }
  local pid rc=0 files=()
  pid="$(node_proc_pid)"
  [ -n "${pid}" ] || { echo "no ${NODE_NAME} process"; dump_node_log; return 1; }
  kill -INT "${pid}"
  sleep 0.05
  alive "${pid}" || { echo "node already gone 0.05 s after the first SIGINT"; dump_node_log; return 1; }
  kill -INT "${pid}"
  wait_group_gone "${NODE_PID}" 15 || { dump_node_log; return 1; }
  wait "${NODE_PID}" || rc=$?
  NODE_PID=""
  echo "node exit code: ${rc}"
  dump_node_log
  [ "${rc}" -eq 0 ]
  [ ! -e "${READY_FILE}" ] || { echo "ready file left: $(cat "${READY_FILE}")"; return 1; }
  mapfile -t files < <(find "${RECORD_DIR}" -maxdepth 1 -name "${NODE_NAME}-*.rrd")
  echo "recordings: ${files[*]}"
  [ "${#files[@]}" -eq 1 ] || { ls -la "${RECORD_DIR}"; return 1; }
  [ -s "${files[0]}" ]
}
