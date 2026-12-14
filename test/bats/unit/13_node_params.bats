#!/usr/bin/env bats

SECTIONS=(serve record timeline show style)

setup_file() {
  load test_helper
  load node_helper
  rs_node_build_once
}

setup() {
  load test_helper
  load node_helper
  node_setup 120
}

teardown() {
  node_teardown
}

file_leaves() {
  python3 -c '
import sys, yaml
def walk(d, pre):
    for k, v in d.items():
        if isinstance(v, dict):
            yield from walk(v, pre + k + ".")
        else:
            yield pre + k
p = yaml.safe_load(open(sys.argv[1]))["/**"]["ros__parameters"]
for s in sys.argv[2:]:
    for n in walk(p.get(s, {}), s + "."):
        print(n)
' "$@" | sort
}

section_names() {
  local re
  re="^($(IFS='|'; echo "${SECTIONS[*]}"))\\."
  grep -E "${re}" | sort || true
}

same_names() {
  local want="$1" got="$2" d
  d="$(diff <(echo "${want}") <(echo "${got}"))" && return 0
  echo "parameter names differ (< param file, > node):"
  echo "${d}"
  return 1
}

log_names() {
  local log="$1" name
  shift
  for name in "$@"; do
    grep -qF "'${name}'" <<<"${log}" || { echo "log does not name '${name}'"; return 1; }
  done
}

failed_at_declaration() {
  grep -qF "'${2}': parameter was declared as non-optional" <<<"$1" ||
    { echo "'${2}' did not fail when the node declared it"; return 1; }
}

missing_param_fails() {
  local params="$1" name="$2" f
  f="${BATS_TEST_TMPDIR}/no_${name//./_}.param.yaml"
  param_edit "${params}" "${f}" "${name}"
  run_node --params-file "${f}"
  exited_by_itself || { echo "without ${name}"; return 1; }
  log_names "${output}" "${name}"
  failed_at_declaration "${output}" "${name}"
}

@test "a param file without one serve/record/timeline/show/style setting: node fails naming it (every setting)" {
  require_build
  local params names=() name
  params="$(repo_params)" || return 1
  mapfile -t names < <(file_leaves "${params}" "${SECTIONS[@]}")
  [ "${#names[@]}" -gt 0 ] || { echo "no settings in ${params}"; return 1; }
  for name in "${names[@]}"; do
    missing_param_fails "${params}" "${name}" || return 1
  done
}

@test "-p serve.grpc_port equal to serve.web_port: node fails naming both" {
  require_build
  local params web
  params="$(repo_params)" || return 1
  web="$(param_get "${params}" serve.web_port)" || return 1
  run_node --params-file "${params}" -p "serve.grpc_port:=${web}"
  exited_by_itself
  log_names "${output}" serve.web_port serve.grpc_port
}

@test "ros2 param list: serve/record/timeline/show/style are exactly the repo param file's leaves" {
  local params want got
  params="$(repo_params)" || return 1
  want="$(file_leaves "${params}" "${SECTIONS[@]}")"
  start_run --params-file "${params}"
  got="$(node_param_names | section_names)"
  [ -n "${got}" ] || { echo "node lists no ${SECTIONS[*]} parameters"; return 1; }
  same_names "${want}" "${got}"
}

@test "self-check: the name comparison fails when the node lists one parameter too few or too many" {
  local f want got
  f="${RS_SRC}/config/visualizer.param.yaml"
  want="$(file_leaves "${f}" "${SECTIONS[@]}")"
  got="$(sed 1d <<<"${want}")"
  run same_names "${want}" "${got}"
  echo "${output}"
  [ "${status}" -ne 0 ]
  got="$(printf '%s\nstyle.bogus\n' "${want}" | sort)"
  run same_names "${want}" "${got}"
  echo "${output}"
  [ "${status}" -ne 0 ]
  run same_names "${want}" "${want}"
  [ "${status}" -eq 0 ]
}

@test "self-check: a param file with one setting fewer does not match the running node" {
  local params short want got
  params="$(repo_params)" || return 1
  short="${BATS_TEST_TMPDIR}/short.param.yaml"
  param_edit "${params}" "${short}" style.axis_length
  want="$(file_leaves "${short}" "${SECTIONS[@]}")"
  start_run --params-file "${params}"
  got="$(node_param_names | section_names)"
  [ -n "${got}" ] || return 1
  run same_names "${want}" "${got}"
  echo "${output}"
  [ "${status}" -ne 0 ]
  grep -qF style.axis_length <<<"${output}"
}

@test "self-check: section_names keeps only the five sections" {
  local got
  got="$(printf '%s\n' topics.input.frame qos.input.frame.depth use_sim_time serve.web_port style.axis_length showx.y |
    section_names)"
  echo "${got}"
  [ "${got}" = "$(printf '%s\n' serve.web_port style.axis_length)" ]
}

@test "self-check: the log check fails on a log naming another parameter, and on exit 0" {
  run log_names "visualizer: parameter 'serve.grpc_port': missing" serve.web_port
  echo "${output}"
  [ "${status}" -ne 0 ]
  run log_names "visualizer: parameter 'show.pose_comparisons': missing" show.poses
  echo "${output}"
  [ "${status}" -ne 0 ]
  log_names "visualizer: parameter 'show.poses': missing" show.poses
  run bash -c 'status=0; '"$(declare -f exited_by_itself)"'; exited_by_itself'
  echo "${output}"
  [ "${status}" -ne 0 ]
}

@test "self-check: the declaration check fails when only settings() names the missing parameter" {
  run failed_at_declaration "visualizer: parameter 'style.axis_length': missing" style.axis_length
  echo "${output}"
  [ "${status}" -ne 0 ]
  run failed_at_declaration "visualizer: parameter 'style.plane_half_size': parameter was declared as non-optional but no value was available" style.axis_length
  echo "${output}"
  [ "${status}" -ne 0 ]
  failed_at_declaration "visualizer: parameter 'style.axis_length': parameter was declared as non-optional but no value was available" style.axis_length
}
