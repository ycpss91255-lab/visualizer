#!/usr/bin/env bats

setup() {
  load test_helper
  DF="${RS_SRC}/Dockerfile"
  MAIN="${RS_SRC}/.github/workflows/main.yaml"
  WORKER_DIR="${RS_SRC}/.base/script/ci/build_worker"
}

stage_parents() {
  awk 'toupper($1) == "FROM" {
         n = 2; while ($n ~ /^--/) n++
         if (toupper($(n + 1)) == "AS") print $(n + 2), $n
       }' "$1"
}

stage_chain() {
  local df="$1" s="$2" stages
  stages="$(stage_parents "${df}")"
  while awk -v s="${s}" '$1 == s {f = 1} END {exit !f}' <<<"${stages}"; do
    echo "${s}"
    s="$(awk -v s="${s}" '$1 == s {print $2}' <<<"${stages}")"
  done
}

stage_body() {
  awk -v s="$2" '
    /^[[:space:]]*#/ { next }
    {
      line = cont $0
      if (sub(/\\[[:space:]]*$/, "", line)) { cont = line " "; next }
      cont = ""
      if (toupper($1) == "FROM") { n = 2; while ($n ~ /^--/) n++; cur = (toupper($(n + 1)) == "AS") ? $(n + 2) : "" ; next }
      if (cur == s) print line
    }' "$1"
}

check_runtime_layout() {
  local df="$1" roster chain s
  roster="$(DOCKERFILE="${df}" bash "${WORKER_DIR}/stage_names.sh")" || return 1
  grep -qx runtime <<<"${roster}" || { echo "${df}: no runtime stage"; return 1; }
  grep -qx runtime-test <<<"${roster}" || { echo "${df}: no runtime-test stage"; return 1; }
  chain="$(stage_chain "${df}" runtime)"
  echo "runtime chain: ${chain//$'\n'/ <- }"
  for s in rust-base devel-base devel devel-test; do
    grep -qx "${s}" <<<"${chain}" && { echo "${df}: runtime is built on ${s}"; return 1; }
  done
  [ "$(awk '$1 == "runtime-test" {print $2}' <<<"$(stage_parents "${df}")")" = runtime ] ||
    { echo "${df}: runtime-test is not FROM runtime"; return 1; }
  stage_body "${df}" runtime-test | grep -qE '^COPY .*test/bats/smoke/runtime-test/' ||
    { echo "${df}: runtime-test does not COPY test/bats/smoke/runtime-test/"; return 1; }
  stage_body "${df}" runtime-test | grep -qE '^RUN .*bats ' ||
    { echo "${df}: runtime-test does not RUN bats"; return 1; }
}

fixture() {
  local f="${BATS_TEST_TMPDIR}/$1.Dockerfile"
  shift
  printf '%s\n' 'FROM ubuntu AS rust-base' 'FROM rust-base AS devel' 'RUN true' "$@" >"${f}"
  echo "${f}"
}

GOOD_TEST=('FROM runtime AS runtime-test' 'COPY test/bats/smoke/runtime-test/ /smoke_test/' 'RUN bats /smoke_test/')

@test "Dockerfile 有 runtime 與 runtime-test stage，runtime 不建在 Rust 工具鏈 stage 上" {
  run check_runtime_layout "${DF}"
  echo "${output}"
  [ "${status}" -eq 0 ]
}

@test "runtime stage 檢查接受獨立 base 上的 runtime" {
  run check_runtime_layout "$(fixture good 'FROM ubuntu AS runtime-base' 'FROM runtime-base AS runtime' "${GOOD_TEST[@]}")"
  echo "${output}"
  [ "${status}" -eq 0 ]
}

@test "runtime stage 檢查拒絕錯誤的結構" {
  local name
  declare -A cases=(
    [no_runtime_test]='FROM ubuntu AS runtime'
    [runtime_from_devel]='FROM devel AS runtime'
    [runtime_from_rust_base]='FROM rust-base AS runtime'
    [test_not_from_runtime]='FROM ubuntu AS runtime|FROM ubuntu AS runtime-test|COPY test/bats/smoke/runtime-test/ /s/|RUN bats /s/'
    [test_without_suite]='FROM ubuntu AS runtime|FROM runtime AS runtime-test|RUN bats /s/'
    [test_without_bats]='FROM ubuntu AS runtime|FROM runtime AS runtime-test|COPY test/bats/smoke/runtime-test/ /s/|RUN true'
    [only_commented]='# FROM ubuntu AS runtime|# FROM runtime AS runtime-test'
  )
  for name in "${!cases[@]}"; do
    IFS='|' read -r -a lines <<<"${cases[${name}]}"
    [[ "${name}" == runtime_from_* ]] && lines+=("${GOOD_TEST[@]}")
    run check_runtime_layout "$(fixture "${name}" "${lines[@]}")"
    echo "${name}: ${output}"
    [ "${status}" -ne 0 ] || { echo "${name}: accepted"; return 1; }
  done
}

@test "CI 的每個 build-worker 呼叫都會建置並測試 runtime-test" {
  local job req got n=0
  while IFS= read -r job; do
    n=$((n + 1))
    req="$(yq ".jobs.\"${job}\".with.build_runtime // \"\"" "${MAIN}")"
    got="$(DOCKERFILE="${DF}" BUILD_RUNTIME="${req}" bash "${WORKER_DIR}/runtime_stages.sh")" || return 1
    echo "job ${job}: build_runtime=[${req}] -> ${got}"
    [ "${got}" = true ] || return 1
  done < <(yq '.jobs | to_entries | map(select((.value.uses // "") | test("^ycpss91255-lab/base/\\.github/workflows/build-worker\\.ya?ml@"))) | .[].key' "${MAIN}")
  [ "${n}" -gt 0 ]
}
