#!/usr/bin/env bats

setup() {
  load test_helper
  TEMPLATE='ros_node-rs'
}

scan() {
  grep -rnE --exclude-dir=.base --exclude-dir=.git --exclude-dir=target \
    --exclude="$(basename "${BATS_TEST_FILENAME}")" "$1" "${RS_SRC}"
}

@test "test/bats/image/test_helper.bash 的 RS_SPEC_REPO 預設是 visualizer-spec" {
  local got
  got="$(env -u RS_SPEC_REPO RS_SRC="${RS_SRC}" bash -c \
    'BATS_TEST_DIRNAME="$1/test/bats/image"; source "$1/test/bats/image/test_helper.bash"; printf %s "${RS_SPEC_REPO}"' \
    _ "${RS_SRC}")"
  echo "RS_SPEC_REPO 預設=[${got}]"
  [ "${got}" = visualizer-spec ]
}

@test "repo 內（.base/ 除外）沒有以範本名稱為預設的 RS_SPEC_REPO" {
  run scan "RS_SPEC_REPO:?[-=][\"']?${TEMPLATE}"
  echo "${output}"
  [ "${status}" -eq 1 ]
}

@test "repo 內（.base/ 除外）沒有以範本名稱為名的映像標籤（掛載路徑 /src/ros_node-rs 不算）" {
  run scan "(^|[^[:alnum:]_./-])${TEMPLATE}(-[[:alnum:]_.-]+)?:[[:alnum:]_.\$\{]"
  echo "${output}"
  [ "${status}" -eq 1 ]
  run scan "((-t|--tag)[[:space:]=]+|(image|image_name|IMAGE_NAME|IMAGE)[\"']?[[:space:]]*[:=][[:space:]]*)[\"']?${TEMPLATE}([^[:alnum:]_./#-]|-[[:alnum:]_.-]|\$)"
  echo "${output}"
  [ "${status}" -eq 1 ]
}
