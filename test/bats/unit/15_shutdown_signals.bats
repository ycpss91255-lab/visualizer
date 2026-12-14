#!/usr/bin/env bats

READY_NAME=t.visualizer
FRAME_TOPIC=/t/visualizer/input/frame
FRAME_TYPE=vision_interfaces/msg/Frame
FRAME_ENTITY=/camera/image

setup_file() {
  load test_helper
  load node_helper
  rs_node_build_once
  rs_rrd_entities_build_once
  rs_kill_at_unlink_build_once
}

setup() {
  load test_helper
  load node_helper
  node_setup 222
  NODE_BIN="${NODE_WS}/install/node_ros/lib/node_ros/${NODE_NAME}"
  READY_BIN="${NODE_WS}/install/node_ros/lib/node_ros/node_ready"
  RRD_ENTITIES="${RS_WS}/rrd_entities/bin"
  KILL_AT_UNLINK_SO="${RS_WS}/kill_at_unlink/kill_at_unlink.so"
  export ROS_NODE_READY_DIR="${BATS_TEST_TMPDIR}/ready"
  mkdir -p "${ROS_NODE_READY_DIR}"
  READY_FILE="${ROS_NODE_READY_DIR}/${READY_NAME}"
  RECORD_DIR="${BATS_TEST_TMPDIR}/record"
  mkdir -p "${RECORD_DIR}"
}

teardown() {
  node_teardown
}

rs_rrd_entities_build_once() {
  local dir="${RS_WS}/rrd_entities" src rc=0
  if [[ ! -f "${dir}/build.status" ]]; then
    mkdir -p "${dir}"
    src="$(rs_stage_src)"
    cargo build --locked --example rrd_entities -p visualizer_core \
      --manifest-path "${src}/Cargo.toml" >"${dir}/build.log" 2>&1 || rc=$?
    [[ "${rc}" -ne 0 ]] || cp "${CARGO_TARGET_DIR}/debug/examples/rrd_entities" "${dir}/bin" || rc=$?
    echo "${rc}" >"${dir}/build.status"
  fi
}

rs_kill_at_unlink_build_once() {
  local dir="${RS_WS}/kill_at_unlink" rc=0
  if [[ ! -f "${dir}/build.status" ]]; then
    mkdir -p "${dir}"
    cc -shared -fPIC -o "${dir}/kill_at_unlink.so" "${RS_FIXTURES}/shutdown/kill_at_unlink.c" -ldl \
      >"${dir}/build.log" 2>&1 || rc=$?
    echo "${rc}" >"${dir}/build.status"
  fi
}

require_kill_at_unlink() {
  [[ "$(cat "${RS_WS}/kill_at_unlink/build.status")" == "0" ]] || {
    echo "cc kill_at_unlink.so failed:"
    cat "${RS_WS}/kill_at_unlink/build.log"
    return 1
  }
}

require_rrd_entities() {
  [[ "$(cat "${RS_WS}/rrd_entities/build.status")" == "0" ]] || {
    echo "cargo build --example rrd_entities failed:"
    tail -n 40 "${RS_WS}/rrd_entities/build.log"
    return 1
  }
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

wait_ready_file() {
  for _ in $(seq 1 60); do
    alive "${NODE_PID}" || { echo "node exited early"; dump_node_log; return 1; }
    [[ -s "${READY_FILE}" ]] && return 0
    sleep 0.5
  done
  echo "no ready file ${READY_FILE} within 30 s"
  dump_node_log
  return 1
}

wait_group_gone() {
  local pgid="$1" limit="$2"
  for _ in $(seq 1 $((limit * 10))); do
    group_alive "${pgid}" || return 0
    sleep 0.1
  done
  echo "group ${pgid} still running ${limit} s after the signal:"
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

rrd_rows() {
  awk -F '\t' -v e="$2" '$1 == e { print $2 }' <<<"$1"
}

start_recording_node() {
  start_node env "$@" RERUN_FLUSH_TICK_SECS=3600 RERUN_FLUSH_NUM_BYTES=1000000000 RERUN_FLUSH_NUM_ROWS=1000000000 \
    "${NODE_BIN}" --ros-args -r __ns:=/t --params-file "$(repo_params)" \
    -p record.enabled:=true \
    -p "record.dir:=${RECORD_DIR}" \
    -p serve.web_port:=19222 \
    -p serve.grpc_port:=19223
}

signal_twice() {
  local first="$1" second="$2" pid
  pid="$(node_proc_pid)"
  [ -n "${pid}" ] || { echo "no ${NODE_NAME} process"; dump_node_log; return 1; }
  kill "-${first}" "${pid}"
  sleep 0.05
  alive "${pid}" || { echo "node already gone 0.05 s after the first SIG${first}"; dump_node_log; return 1; }
  kill "-${second}" "${pid}"
}

wait_node_exit() {
  NODE_RC=0
  wait_group_gone "${NODE_PID}" 15 || { dump_node_log; return 1; }
  wait "${NODE_PID}" || NODE_RC=$?
  NODE_PID=""
  echo "node exit code: ${NODE_RC}"
  dump_node_log
}

recording_file() {
  local files=()
  mapfile -t files < <(find "${RECORD_DIR}" -maxdepth 1 -name "${NODE_NAME}-*.rrd")
  echo "recordings: ${files[*]}" >&2
  [ "${#files[@]}" -eq 1 ] || { ls -la "${RECORD_DIR}" >&2; return 1; }
  echo "${files[0]}"
}

assert_frame_recorded() {
  local rrd
  rrd="$(recording_file)" || return 1
  run "${RRD_ENTITIES}" "${rrd}"
  echo "rrd_entities: exit=${status}"
  echo "${output}"
  [ "${status}" -eq 0 ]
  [ "$(rrd_rows "${output}" "${FRAME_ENTITY}")" -ge 1 ] 2>/dev/null ||
    { echo "the Frame is not in the recording: no ${FRAME_ENTITY} rows"; return 1; }
}

record_a_frame() {
  require_build
  require_rrd_entities
  start_recording_node "$@"
  wait_ready || return 1
  pub_frame || { dump_node_log; return 1; }
  sleep 1
}

shutdown_with_two_signals() {
  record_a_frame || return 1
  signal_twice "$1" "$2" || return 1
  wait_node_exit || return 1
  [ "${NODE_RC}" -eq 0 ]
  [ ! -e "${READY_FILE}" ] || { echo "ready file left: $(cat "${READY_FILE}")"; return 1; }
  assert_frame_recorded
}

@test "recording on, SIGINT then SIGINT during shutdown: the node exits 0, deletes its ready file, the .rrd holds the Frame" {
  shutdown_with_two_signals INT INT
}

@test "recording on, SIGTERM then SIGTERM during shutdown: the node exits 0, deletes its ready file, the .rrd holds the Frame" {
  shutdown_with_two_signals TERM TERM
}

@test "recording on, SIGINT then SIGTERM during shutdown: the node exits 0, deletes its ready file, the .rrd holds the Frame" {
  shutdown_with_two_signals INT TERM
}

@test "recording on, SIGINT: the .rrd already holds the Frame when the node goes to delete its ready file" {
  require_kill_at_unlink
  local armed="${BATS_TEST_TMPDIR}/kill_at_unlink.armed"
  record_a_frame "LD_PRELOAD=${KILL_AT_UNLINK_SO}" "KILL_AT_UNLINK=${READY_FILE}" "KILL_AT_UNLINK_ARMED=${armed}" || return 1
  touch "${armed}"
  kill -INT "$(node_proc_pid)"
  wait_node_exit || return 1
  [ "${NODE_RC}" -eq 137 ] || { echo "want 137: killed by kill_at_unlink.so as it unlinks ${READY_FILE}"; return 1; }
  [ -e "${READY_FILE}" ] || { echo "ready file gone: the kill did not stop the unlink"; return 1; }
  assert_frame_recorded
}

@test "ros2 launch, Ctrl-C (SIGINT to ros2 launch and the node): the node exits 0 in the launch log, the group is gone within 5 s" {
  require_build
  export ROS_LOG_DIR="${BATS_TEST_TMPDIR}/roslog"
  local deploy="${BATS_TEST_TMPDIR}/deploy.param.yaml" ports="${BATS_TEST_TMPDIR}/ports.param.yaml"
  param_edit "$(repo_params)" "${ports}" serve.web_port 19224
  param_edit "${ports}" "${deploy}" serve.grpc_port 19225
  start_launch "deploy_param_file:=${deploy}"
  wait_ready_file
  local pgid="${NODE_PID}" gone=0 launch_log launch_pid node_pid
  launch_pid="$(pgrep -P "${pgid}" | head -n 1)"
  node_pid="$(node_proc_pid)"
  [ -n "${launch_pid}" ] && [ -n "${node_pid}" ]
  [ "$(ps -o args= -p "${launch_pid}" | grep -c 'ros2 launch')" -eq 1 ] || { echo "pid ${launch_pid} is $(ps -o args= -p "${launch_pid}")"; false; }
  [ "$(ps -o comm= -p "${node_pid}")" = "${NODE_NAME}" ] || { echo "pid ${node_pid} is $(ps -o args= -p "${node_pid}")"; false; }
  kill -INT "${launch_pid}" "${node_pid}"
  wait_group_gone "${pgid}" 5 || gone=$?
  [ "${gone}" -eq 0 ] || kill -KILL -- "-${pgid}" 2>/dev/null || true
  wait "${pgid}" 2>/dev/null || true
  NODE_PID=""
  dump_node_log
  launch_log="$(find "${ROS_LOG_DIR}" -name launch.log | head -n 1)"
  [ -n "${launch_log}" ] || { echo "no launch.log under ${ROS_LOG_DIR}"; false; }
  echo "launch.log:"
  cat "${launch_log}"
  [ "${gone}" -eq 0 ]
  ! grep -E "\\[${NODE_NAME}-[0-9]+\\]: process has died" "${launch_log}" || false
  grep -E "\\[${NODE_NAME}-[0-9]+\\]: process has finished cleanly" "${launch_log}"
}

@test "self-check: rrd_rows reads the row count of one entity from rrd_entities output" {
  local out
  out="$(printf '%s\t%s\n' /camera/image 2 /camera/image/cup/1 3)"
  [ "$(rrd_rows "${out}" /camera/image)" = "2" ]
  [ -z "$(rrd_rows "${out}" /scene)" ]
}
