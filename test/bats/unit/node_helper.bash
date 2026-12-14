NODE_NAME=visualizer
NODE=/t/${NODE_NAME}
PORTS=(frame segmentation mask_comparisons object_geometries object_poses pose_comparisons)
NODE_WS="${RS_WS}/node_ws"
NODE_SRC="${RS_WS}/node_src"

RS_PLANTED_CONFIG=(config/shell/x config/shell/extra.param.yaml config/notes.txt)

node_setup() {
  if [[ -f "${NODE_WS}/install/setup.bash" ]]; then
    # shellcheck disable=SC1091
    source "${NODE_WS}/install/setup.bash"
  fi
  NODE_LOG="${BATS_TEST_TMPDIR}/node.log"
  NODE_PID=""
  PUB_PID=""
  export ROS_DOMAIN_ID=$(($1 + BATS_TEST_NUMBER))
  export ROS_LOCALHOST_ONLY=1
}

node_teardown() {
  local pid
  for pid in "${PUB_PID}" "${NODE_PID}"; do
    [[ -n "${pid}" ]] || continue
    kill -INT -- "-${pid}" 2>/dev/null || kill -INT "${pid}" 2>/dev/null || true
    for _ in 1 2 3 4 5 6 7 8 9 10; do
      kill -0 "${pid}" 2>/dev/null || break
      sleep 0.5
    done
    kill -KILL -- "-${pid}" 2>/dev/null || kill -KILL "${pid}" 2>/dev/null || true
  done
  wait 2>/dev/null || true
  timeout --kill-after=5 30 ros2 daemon stop >/dev/null 2>&1 || true
}

rs_node_build_once() {
  local ws="${NODE_WS}"
  if [[ ! -f "${ws}/build.status" ]]; then
    local src="${NODE_SRC}" rc=0 f
    rm -rf "${src}"
    mkdir -p "${src}" "${ws}"
    cp -a "${RS_SRC}/." "${src}/"
    rm -rf "${src}/target"
    for f in "${RS_PLANTED_CONFIG[@]}"; do
      mkdir -p "$(dirname "${src}/${f}")"
      echo "planted by the spec: must not be installed" >"${src}/${f}"
    done
    (
      cd "${ws}" &&
        COLCON_LOG_PATH="${ws}/log" colcon build \
          --base-paths "${src}" \
          --packages-up-to node_ros \
          --build-base "${ws}/build" \
          --install-base "${ws}/install" \
          --event-handlers console_direct+
    ) >"${ws}/build.log" 2>&1 || rc=$?
    echo "${rc}" >"${ws}/build.status"
  fi
}

require_build() {
  if [[ "$(cat "${NODE_WS}/build.status")" != "0" ]]; then
    echo "colcon build of node_ros failed:"
    tail -n 60 "${NODE_WS}/build.log"
    return 1
  fi
  [[ -f "${NODE_WS}/install/setup.bash" ]] || { echo "no install/setup.bash"; return 1; }
}

share_dir() {
  timeout --kill-after=5 60 ros2 pkg prefix --share node_ros 2>/dev/null
}

repo_params() {
  local f
  f="$(share_dir)/config/${NODE_NAME}.param.yaml"
  [[ -f "${f}" ]] || { echo "not installed: ${f}" >&2; return 1; }
  echo "${f}"
}

param_get() {
  python3 -c '
import sys, yaml
v = yaml.safe_load(open(sys.argv[1]))["/**"]["ros__parameters"]
for k in sys.argv[2].split("."):
    v = v[k]
print(v)
' "$1" "$2"
}

param_edit() {
  python3 -c '
import sys, yaml
d = yaml.safe_load(open(sys.argv[1]))
root = d["/**"]["ros__parameters"]
*path, last = sys.argv[3].split(".")
chain = [root]
for k in path:
    chain.append(chain[-1].setdefault(k, {}))
if len(sys.argv) > 4:
    chain[-1][last] = yaml.safe_load(sys.argv[4])
else:
    del chain[-1][last]
    for parent, k in reversed(list(zip(chain, path))):
        if parent[k]:
            break
        del parent[k]
yaml.safe_dump(d, open(sys.argv[2], "w"))
' "$@"
}

start_node() {
  timeout --signal=INT --kill-after=5 120 "$@" >"${NODE_LOG}" 2>&1 3>&- &
  NODE_PID=$!
}

start_launch() {
  require_build || return 1
  local wrapper="${BATS_TEST_TMPDIR}/wrap.launch.xml" a args=""
  for a in "$@"; do
    args+="      <arg name=\"${a%%:=*}\" value=\"${a#*:=}\"/>"$'\n'
  done
  cat >"${wrapper}" <<XML
<launch>
  <group>
    <push-ros-namespace namespace="t"/>
    <include file="\$(find-pkg-share node_ros)/launch/${NODE_NAME}.launch.xml">
${args}    </include>
  </group>
</launch>
XML
  start_node ros2 launch "${wrapper}"
}

start_run() {
  require_build || return 1
  start_node ros2 run node_ros "${NODE_NAME}" --ros-args -r __ns:=/t "$@"
}

dump_node_log() {
  echo "node log:"
  cat "${NODE_LOG}"
}

run_node() {
  require_build || return 1
  run timeout --signal=INT --kill-after=5 30 ros2 run node_ros "${NODE_NAME}" --ros-args -r __ns:=/t "$@"
  echo "exit=${status}"
  echo "${output}"
}

exited_by_itself() {
  [ "${status}" -ne 0 ] || { echo "node exited 0"; return 1; }
  [ "${status}" -ne 124 ] && [ "${status}" -ne 137 ] ||
    { echo "node did not exit by itself (timeout: exit ${status})"; return 1; }
}

node_param() {
  local name="$1" out="" deadline=$((SECONDS + 30))
  while ((SECONDS < deadline)); do
    if ! kill -0 "${NODE_PID}" 2>/dev/null; then
      echo "node exited early" >&2
      cat "${NODE_LOG}" >&2
      return 1
    fi
    out="$(timeout --kill-after=2 10 ros2 param get --no-daemon "${NODE}" "${name}" 2>&1)" &&
      [[ "${out}" == *" value is: "* ]] && { echo "${out#* value is: }"; return 0; }
    sleep 1
  done
  echo "timed out reading ${name} from ${NODE}; last answer: ${out}" >&2
  cat "${NODE_LOG}" >&2
  return 1
}

node_param_names() {
  local out="" deadline=$((SECONDS + 30))
  while ((SECONDS < deadline)); do
    if ! kill -0 "${NODE_PID}" 2>/dev/null; then
      echo "node exited early" >&2
      cat "${NODE_LOG}" >&2
      return 1
    fi
    out="$(timeout --kill-after=2 10 ros2 param list --no-daemon "${NODE}" 2>/dev/null)" || true
    if grep -q 'topics\.' <<<"${out}"; then
      sed 's/^ *//' <<<"${out}" | grep -v ':$' | sort
      return 0
    fi
    sleep 1
  done
  echo "timed out listing the parameters of ${NODE}; last answer: ${out}" >&2
  cat "${NODE_LOG}" >&2
  return 1
}
