#!/usr/bin/env bats

DEPLOY_ARG=deploy_param_file
QOS_KEYS=(reliability durability history depth)

setup_file() {
  load test_helper
  load node_helper
  rs_node_build_once
}

setup() {
  load test_helper
  load node_helper
  node_setup 170
  REPO_CONFIG="${RS_SRC}/config/visualizer.param.yaml"
  SCHEMA="${RS_SRC}/schema/visualizer.schema.json"
  PS="${RS_SRC}/script/lint/param_schema.sh"
}

teardown() {
  node_teardown
}

flip() {
  case "$1" in
    reliable) echo best_effort ;;
    best_effort) echo reliable ;;
    volatile) echo transient_local ;;
    transient_local) echo volatile ;;
    *) echo "flip: unexpected value $1" >&2; return 1 ;;
  esac
}

schema_check() {
  run "${PS}" "$1" "${SCHEMA}"
  echo "exit=${status}"
  echo "${output}"
}

deploy_file() {
  local f="${BATS_TEST_TMPDIR}/deploy.param.yaml"
  printf '/**:\n  ros__parameters:\n%s\n' "$1" >"${f}"
  echo "${f}"
}

@test "launch with deploy_param_file: the deployment file's topic name wins over the repo file" {
  local deploy got
  deploy="$(deploy_file '    topics:
      input:
        frame: /deploy/frame')"
  start_launch "${DEPLOY_ARG}:=${deploy}"
  got="$(node_param topics.input.frame)" || return 1
  echo "topics.input.frame=[${got}]"
  [ "${got}" = "/deploy/frame" ]
  got="$(node_param topics.input.segmentation)" || return 1
  echo "topics.input.segmentation=[${got}]"
  [ "${got}" = "~/input/segmentation" ]
}

@test "launch with deploy_param_file: the deployment file overrides a QoS parameter" {
  local deploy rel got
  rel="$(flip "$(param_get "${REPO_CONFIG}" qos.input.frame.reliability)")"
  deploy="$(deploy_file "    qos:
      input:
        frame:
          reliability: ${rel}")"
  start_launch "${DEPLOY_ARG}:=${deploy}"
  got="$(node_param qos.input.frame.reliability)" || return 1
  echo "qos.input.frame.reliability=[${got}] want [${rel}]"
  [ "${got}" = "${rel}" ]
}

@test "repo file < deployment file < -p: -p wins (ros2 run)" {
  local deploy got
  deploy="$(deploy_file '    topics:
      input:
        frame: /deploy/frame')"
  start_run --params-file "$(repo_params)" --params-file "${deploy}" \
    -p topics.input.frame:=/cli/frame
  got="$(node_param topics.input.frame)" || return 1
  echo "topics.input.frame=[${got}]"
  [ "${got}" = "/cli/frame" ]
}

@test "repo param file sets qos.input.<port>.{reliability,durability,history,depth} for every port" {
  local port key v
  for port in "${PORTS[@]}"; do
    for key in "${QOS_KEYS[@]}"; do
      v="$(param_get "${REPO_CONFIG}" "qos.input.${port}.${key}" 2>/dev/null)" ||
        { echo "missing qos.input.${port}.${key}"; return 1; }
      echo "qos.input.${port}.${key}=${v}"
    done
  done
}

@test "repo param file: qos.input.* are exactly the input ports, and there is no qos.output" {
  [ -f "${REPO_CONFIG}" ] || { echo "missing ${REPO_CONFIG}"; false; }
  run python3 -c '
import sys, yaml
p = yaml.safe_load(open(sys.argv[1]))["/**"]["ros__parameters"]
want = sorted(sys.argv[2:])
got = sorted(p.get("qos", {}).get("input", {}))
if got != want:
    sys.exit("qos.input ports %s, want %s" % (got, want))
if "output" in p.get("qos", {}):
    sys.exit("qos.output is set: %r" % (p["qos"]["output"],))
' "${REPO_CONFIG}" "${PORTS[@]}"
  echo "${output}"
  [ "${status}" -eq 0 ]
}

@test "schema requires every qos.input.<port>.* key" {
  local port key f
  for port in "${PORTS[@]}"; do
    for key in "${QOS_KEYS[@]}"; do
      f="${BATS_TEST_TMPDIR}/no_${port}_${key}.param.yaml"
      param_edit "${REPO_CONFIG}" "${f}" "qos.input.${port}.${key}"
      schema_check "${f}"
      [ "${status}" -eq 1 ] || { echo "accepted without qos.input.${port}.${key}"; return 1; }
      grep -q "${key}" <<<"${output}" || { echo "does not name ${key}"; return 1; }
    done
  done
}

@test "schema rejects reliability/durability/history values outside the enum" {
  local port key f
  for port in "${PORTS[@]}"; do
    for key in reliability durability history; do
      f="${BATS_TEST_TMPDIR}/bad_${port}_${key}.param.yaml"
      param_edit "${REPO_CONFIG}" "${f}" "qos.input.${port}.${key}" bogus
      schema_check "${f}"
      [ "${status}" -eq 1 ] || { echo "accepted qos.input.${port}.${key}: bogus"; return 1; }
      grep -q "${key}" <<<"${output}" || { echo "does not name ${key}"; return 1; }
    done
  done
}

@test "schema rejects depth 0, a negative depth and a non-integer depth" {
  local port v f n=0
  for port in "${PORTS[@]}"; do
    for v in 0 -1 2.5 '"ten"'; do
      n=$((n + 1))
      f="${BATS_TEST_TMPDIR}/depth_${n}.param.yaml"
      param_edit "${REPO_CONFIG}" "${f}" "qos.input.${port}.depth" "${v}"
      schema_check "${f}"
      [ "${status}" -eq 1 ] || { echo "accepted qos.input.${port}.depth: ${v}"; return 1; }
      grep -q depth <<<"${output}" || { echo "does not name depth"; return 1; }
    done
  done
}

@test "schema accepts the other value of each two-valued policy" {
  local port key v f
  for port in "${PORTS[@]}"; do
    for key in reliability durability; do
      v="$(param_get "${REPO_CONFIG}" "qos.input.${port}.${key}")"
      f="${BATS_TEST_TMPDIR}/alt_${port}_${key}.param.yaml"
      param_edit "${REPO_CONFIG}" "${f}" "qos.input.${port}.${key}" "$(flip "${v}")"
      schema_check "${f}"
      [ "${status}" -eq 0 ] || { echo "rejected qos.input.${port}.${key}: $(flip "${v}")"; return 1; }
    done
  done
}

@test "schema rejects a qos.output section" {
  local f="${BATS_TEST_TMPDIR}/qos_output.param.yaml"
  param_edit "${REPO_CONFIG}" "${f}" qos.output.data \
    '{reliability: reliable, durability: volatile, history: keep_last, depth: 10}'
  schema_check "${f}"
  [ "${status}" -eq 1 ]
  grep -q output <<<"${output}"
}

@test "-p qos.input.<port>.reliability is the node's value (every port)" {
  local port args=() rel got
  rel="$(flip "$(param_get "${REPO_CONFIG}" qos.input.frame.reliability)")"
  for port in "${PORTS[@]}"; do
    args+=(-p "qos.input.${port}.reliability:=${rel}")
  done
  start_run --params-file "$(repo_params)" "${args[@]}"
  for port in "${PORTS[@]}"; do
    got="$(node_param "qos.input.${port}.reliability")" || return 1
    echo "qos.input.${port}.reliability=[${got}] want [${rel}]"
    [ "${got}" = "${rel}" ] || return 1
  done
}

@test "a param file without a qos.input.<port>.* key: node fails naming it" {
  require_build
  local params port key f
  params="$(repo_params)"
  for port in "${PORTS[@]}"; do
    for key in "${QOS_KEYS[@]}"; do
      [[ "${port}" == frame || "${key}" == depth ]] || continue
      f="${BATS_TEST_TMPDIR}/no_${port}_${key}.param.yaml"
      param_edit "${params}" "${f}" "qos.input.${port}.${key}"
      run_node --params-file "${f}"
      exited_by_itself || return 1
      grep -qF "qos.input.${port}.${key}" <<<"${output}" ||
        { echo "log does not name qos.input.${port}.${key}"; return 1; }
    done
  done
}

@test "an invalid QoS value at start: node fails naming the parameter" {
  run_node --params-file "$(repo_params)" -p qos.input.pose_comparisons.reliability:=bogus
  exited_by_itself
  grep -qF 'qos.input.pose_comparisons.reliability' <<<"${output}"
}

@test "share/node_ros/config holds exactly the top-level config/*.param.yaml files" {
  require_build
  local share want got
  share="$(share_dir)"
  want="$(cd "${RS_SRC}/config" && find . -maxdepth 1 -type f -name '*.param.yaml' | sort)"
  got="$(cd "${share}/config" && find . ! -type d | sort)"
  echo "want:"; echo "${want}"
  echo "got:"; echo "${got}"
  [ -n "${want}" ]
  [ "${got}" = "${want}" ]
}

@test "the planted base component dir config/shell/ is not installed" {
  require_build
  local share
  share="$(share_dir)"
  [ ! -e "${share}/config/shell" ] || { echo "installed: ${share}/config/shell"; ls -R "${share}/config"; false; }
  [ ! -e "${share}/config/notes.txt" ] || { echo "installed: ${share}/config/notes.txt"; false; }
}
