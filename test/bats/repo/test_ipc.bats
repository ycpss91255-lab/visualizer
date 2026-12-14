#!/usr/bin/env bats

setup() {
  load test_helper
}

stage_setting() {
  yq -p toml -oy ".[\"stage:$1\"][\"$2\"] // \"\"" "${RS_SRC}/setup.toml"
}

@test "setup.toml: the devel-test stage (just test container) sets network.ipc = private" {
  run stage_setting devel-test network.ipc
  echo "exit=${status} [\"stage:devel-test\"] network.ipc=[${output}] want private"
  [ "${status}" -eq 0 ]
  [ "${output}" = "private" ]
}

@test "self-check: stage_setting reads a quoted dotted key from a stage table" {
  local root="${BATS_TEST_TMPDIR}/repo"
  mkdir -p "${root}"
  printf '%s\n' '["stage:devel-test"]' '"network.mode" = "bridge"' '"network.ipc" = "shareable"' >"${root}/setup.toml"
  RS_SRC="${root}" run stage_setting devel-test network.ipc
  echo "${output}"
  [ "${output}" = "shareable" ]
  RS_SRC="${root}" run stage_setting runtime-test network.ipc
  echo "${output}"
  [ -z "${output}" ]
}
