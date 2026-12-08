#!/usr/bin/env bats
# The node visualizer, built and started (adapted from the template's
# example-node spec, ros_node-rs README "從範本建立 node repo" step 5).
#
# Structure under test:
#   - node `visualizer`: the bin target of the ros crate (ros/src/main.rs,
#     Cargo package node_ros), runnable as `ros2 run node_ros visualizer`.
#     ROS package node_ros (ros/package.xml, colcon-ros-cargo).
#   - Ports: inputs only, named by meaning (PORTS in node_helper.bash):
#     frame, segmentation, mask_comparisons, object_geometries,
#     object_poses, pose_comparisons. No output port. Each input port has
#     the topic name parameter topics.input.<port> (repo default
#     ~/input/<port>) and qos.input.<port>.*; there is no topics.output.*
#     and no qos.output.*. All of them are mandatory, with no default in
#     code (doc/node-spec.md of the template).
#   - config/visualizer.param.yaml, schema/visualizer.schema.json and
#     launch/visualizer.launch.xml live at the repo root and are installed
#     to share/node_ros/{config,schema,launch}/.
#
# The subscriptions themselves (message types, conversion to the core) come
# with the ROS subscription layer; here the node is checked through its
# parameters.

setup_file() {
  load test_helper
  load node_helper
  rs_node_build_once
}

setup() {
  load test_helper
  load node_helper
  node_setup 140
}

teardown() {
  node_teardown
}

# --- build and install -------------------------------------------------------

@test "colcon builds the repo: ROS package node_ros with executable visualizer" {
  require_build
  run ros2 pkg executables node_ros
  echo "${output}"
  [ "${status}" -eq 0 ]
  grep -qx 'node_ros visualizer' <<<"${output}"
}

@test "the template's example node ros_node is gone" {
  require_build
  run ros2 pkg executables node_ros
  echo "${output}"
  [ "${status}" -eq 0 ]
  ! grep -qx 'node_ros ros_node' <<<"${output}"
  local f
  for f in config/ros_node.param.yaml schema/ros_node.schema.json launch/ros_node.launch.xml \
    ros/share/config/ros_node.param.yaml; do
    [ ! -e "${RS_SRC}/${f}" ] && [ ! -L "${RS_SRC}/${f}" ] || { echo "still there: ${f}"; return 1; }
  done
}

@test "visualizer is the bin target of the ros crate (ros/src/main.rs)" {
  local meta
  meta="$(rs_cargo_metadata)"
  python3 -c '
import json, os, sys
meta = json.load(sys.stdin)
want = os.path.realpath(os.path.join(sys.argv[1], "ros", "src", "main.rs"))
for p in meta["packages"]:
    if p["name"] != "node_ros":
        continue
    for t in p["targets"]:
        if t["name"] == "visualizer" and "bin" in t["kind"]:
            got = os.path.realpath(t["src_path"])
            if got != want:
                sys.exit("visualizer bin src_path %s, want %s" % (got, want))
            sys.exit(0)
    sys.exit("node_ros has no bin target visualizer: %s"
             % [(t["name"], t["kind"]) for t in p["targets"]])
sys.exit("no package node_ros")
' "$(rs_stage_src)" <<<"${meta}"
}

@test "config, schema and launch files are installed to share/node_ros" {
  require_build
  local share f
  share="$(share_dir)"
  echo "share=${share}"
  for f in config/visualizer.param.yaml schema/visualizer.schema.json launch/visualizer.launch.xml; do
    [[ -f "${share}/${f}" ]] || { echo "missing ${share}/${f}"; return 1; }
    cmp -s "${share}/${f}" "${RS_SRC}/${f}" || { echo "${f} differs from the repo copy"; return 1; }
  done
}

@test "ros/share/config/visualizer.param.yaml is a symlink to config/visualizer.param.yaml" {
  local link="${RS_SRC}/ros/share/config/visualizer.param.yaml"
  [ -L "${link}" ] || { echo "not a symlink: ros/share/config/visualizer.param.yaml"; false; }
  [ "$(readlink "${link}")" = "../../../config/visualizer.param.yaml" ]
}

# --- running node ------------------------------------------------------------

@test "ros2 launch (namespace /t): /t/visualizer has topics.input.<port> = ~/input/<port> for every port" {
  start_launch
  local port got
  for port in "${PORTS[@]}"; do
    got="$(node_param "topics.input.${port}")" || return 1
    echo "topics.input.${port}=[${got}]"
    [ "${got}" = "~/input/${port}" ] || return 1
  done
}

@test "ros2 launch: the node has exactly the input ports, and no output port parameter" {
  start_launch
  local names want got
  names="$(node_param_names)" || return 1
  echo "parameters:"; echo "${names}"
  want="$(printf '%s\n' "${PORTS[@]}" | sort)"
  got="$(sed -n 's/^topics\.input\.\([^.]*\)$/\1/p' <<<"${names}" | sort)"
  echo "topics.input ports: [${got}]"
  [ "${got}" = "${want}" ]
  got="$(grep -E '^(topics|qos)\.output\.' <<<"${names}" || true)"
  [ -z "${got}" ] || { echo "output port parameters: ${got}"; false; }
}

@test "ros2 run with -p topics.input.frame:=/a overrides the param file" {
  start_run --params-file "$(repo_params)" -p topics.input.frame:=/a
  local got
  got="$(node_param topics.input.frame)" || return 1
  echo "topics.input.frame=[${got}]"
  [ "${got}" = "/a" ]
}

@test "ros2 run without a param file: exits non-zero and logs a missing parameter" {
  require_build
  local params names
  params="$(repo_params)"
  # Every parameter the repo file sets (dotted names); the log must name one.
  names="$(python3 -c '
import sys, yaml
def walk(d, pre):
    for k, v in d.items():
        if isinstance(v, dict):
            yield from walk(v, pre + k + ".")
        else:
            yield pre + k
for n in walk(yaml.safe_load(open(sys.argv[1]))["/**"]["ros__parameters"], ""):
    print(n)
' "${params}")"
  run_node
  exited_by_itself
  grep -qFf <(printf '%s\n' "${names}") <<<"${output}" ||
    { echo "log names none of: ${names}"; false; }
}

@test "ros2 run with a param file lacking topics.input.<port>: fails naming it (every port)" {
  require_build
  local params port partial
  params="$(repo_params)"
  for port in "${PORTS[@]}"; do
    partial="${BATS_TEST_TMPDIR}/no_${port}.param.yaml"
    param_edit "${params}" "${partial}" "topics.input.${port}"
    run_node --params-file "${partial}"
    exited_by_itself || return 1
    grep -qF "topics.input.${port}" <<<"${output}" || { echo "log does not name topics.input.${port}"; return 1; }
  done
}

# --- repo param file vs schema (gate) -----------------------------------------
# In this suite, not test/bats/repo: param_schema.sh needs PyYAML and
# jsonschema, which the devel-test image has and the test-tools image lacks.

@test "repo root has config/visualizer.param.yaml and schema/visualizer.schema.json" {
  [ -f "${RS_SRC}/config/visualizer.param.yaml" ] || { echo "missing config/visualizer.param.yaml"; false; }
  [ -f "${RS_SRC}/schema/visualizer.schema.json" ] || { echo "missing schema/visualizer.schema.json"; false; }
}

@test "param_schema.sh --repo . passes on the repo root" {
  [ -f "${RS_SRC}/config/visualizer.param.yaml" ] || { echo "missing config/visualizer.param.yaml"; false; }
  cd "${RS_SRC}"
  run script/lint/param_schema.sh --repo .
  echo "exit=${status}"
  echo "${output}"
  [ "${status}" -eq 0 ]
}

@test "repo param file: topics.input.<port> is ~/input/<port> for every port" {
  local port got
  for port in "${PORTS[@]}"; do
    got="$(param_get "${RS_SRC}/config/visualizer.param.yaml" "topics.input.${port}")" ||
      { echo "missing topics.input.${port}"; return 1; }
    echo "topics.input.${port}=[${got}]"
    [ "${got}" = "~/input/${port}" ] || return 1
  done
}

@test "the schema requires topics.input.<port> for every port" {
  [ -f "${RS_SRC}/config/visualizer.param.yaml" ] || { echo "missing config/visualizer.param.yaml"; false; }
  local port partial
  for port in "${PORTS[@]}"; do
    partial="${BATS_TEST_TMPDIR}/no_${port}.param.yaml"
    param_edit "${RS_SRC}/config/visualizer.param.yaml" "${partial}" "topics.input.${port}"
    run "${RS_SRC}/script/lint/param_schema.sh" "${partial}" "${RS_SRC}/schema/visualizer.schema.json"
    echo "without topics.input.${port}: exit=${status}"
    echo "${output}"
    [ "${status}" -eq 1 ] || return 1
    grep -qF "${port}" <<<"${output}" || { echo "does not name ${port}"; return 1; }
  done
}

@test "the schema rejects an output port (topics.output.data)" {
  [ -f "${RS_SRC}/config/visualizer.param.yaml" ] || { echo "missing config/visualizer.param.yaml"; false; }
  local f="${BATS_TEST_TMPDIR}/output.param.yaml"
  param_edit "${RS_SRC}/config/visualizer.param.yaml" "${f}" topics.output.data '"~/output/data"'
  run "${RS_SRC}/script/lint/param_schema.sh" "${f}" "${RS_SRC}/schema/visualizer.schema.json"
  echo "exit=${status}"
  echo "${output}"
  [ "${status}" -eq 1 ]
  grep -q 'output' <<<"${output}"
}
