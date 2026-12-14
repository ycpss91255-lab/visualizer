#!/usr/bin/env bats

run_cargo_test() {
  local manifest="$1" log="$2"
  cargo test --workspace --locked --no-fail-fast --manifest-path "${manifest}" >"${log}" 2>&1
}

setup_file() {
  load test_helper
  local src rc=0
  src="$(rs_stage_src)"
  run_cargo_test "${src}/Cargo.toml" "${RS_WS}/cargo_test.log" || rc=$?
  echo "${rc}" >"${RS_WS}/cargo_test.status"
}

setup() {
  load test_helper
  LOG="${RS_WS}/cargo_test.log"
}

every_test_file_ran() {
  local dir="$1" log="$2" f name missing=""
  for f in "${dir}"/*.rs; do
    [ -e "${f}" ] || { echo "no test files in ${dir}"; return 1; }
    name="$(basename "${f}")"
    grep -qE "^ *Running tests/${name} " "${log}" || missing+=" ${name}"
  done
  [ -z "${missing}" ] || { echo "not run:${missing}"; grep -E '^ *Running ' "${log}"; return 1; }
}

@test "cargo test --workspace --locked passes (offline)" {
  local rc
  rc="$(cat "${RS_WS}/cargo_test.status")"
  echo "exit=${rc}"
  [ "${rc}" -eq 0 ] || { tail -n 80 "${LOG}"; false; }
}

@test "cargo test ran node_ros library unit tests (more than 0 passed)" {
  local passed
  passed="$(awk '
    /^ *Running / { cur = ($0 ~ /unittests src\/lib\.rs/ && $0 ~ /\/node_ros-[0-9a-f]+\)/) }
    cur && /^test result:/ {
      for (i = 1; i <= NF; i++) if ($(i + 1) == "passed;") { print $i; exit }
    }
  ' "${LOG}")"
  echo "node_ros lib tests passed: [${passed}]"
  [ -n "${passed}" ] || { echo "no node_ros lib test result in the log:"; grep -E '^ *Running |^test result:' "${LOG}"; false; }
  [ "${passed}" -gt 0 ]
}

@test "cargo test ran every core integration test file (core/tests/*.rs)" {
  every_test_file_ran "${RS_SRC}/core/tests" "${LOG}"
}

@test "cargo test ran every ros integration test file (ros/tests/*.rs)" {
  every_test_file_ran "${RS_SRC}/ros/tests" "${LOG}"
}

@test "every_test_file_ran 自我檢查：log 少一個 ros/tests 檔的 Running 行時失敗並列出該檔" {
  local f first fake
  for f in "${RS_SRC}"/ros/tests/*.rs; do first="$(basename "${f}")"; break; done
  [ -n "${first}" ]
  fake="${BATS_TEST_TMPDIR}/cargo_test_missing_one.log"
  grep -vE "^ *Running tests/${first} " "${LOG}" >"${fake}"
  run every_test_file_ran "${RS_SRC}/ros/tests" "${LOG}"
  [ "${status}" -eq 0 ]
  run every_test_file_ran "${RS_SRC}/ros/tests" "${fake}"
  [ "${status}" -ne 0 ]
  [[ "${output}" == *"not run: ${first}"* ]]
}

@test "cargo test 跑了 visualizer_core 的全部測試：每個測試執行檔 0 failed，passed 合計不少於 core 的 #[test] 數" {
  local names results want got failed
  names="$(cd "${RS_SRC}/core/tests" && ls -1 *.rs | sed 's/\.rs$//' | paste -sd '|')"
  results="$(awk -v names="^(${names})$" '
    /^ *Running / {
      cur = ""
      if ($0 ~ /unittests src\/lib\.rs/ && $0 ~ /\/visualizer_core-[0-9a-f]+\)/) cur = "visualizer_core (lib)"
      else if ($2 ~ /^tests\// ) { n = $2; sub(/^tests\//, "", n); sub(/\.rs$/, "", n); if (n ~ names) cur = "tests/" n ".rs" }
      next
    }
    /^ *Doc-tests / { cur = ($2 == "visualizer_core") ? "visualizer_core (doc)" : ""; next }
    cur != "" && /^test result:/ { print cur ": " $0; cur = "" }
  ' "${LOG}")"
  printf '# %s\n' "${results}" >&3
  [ -n "${results}" ] || { echo "log 裡沒有 visualizer_core 的 test result"; grep -E '^ *(Running|Doc-tests) |^test result:' "${LOG}"; false; }
  failed="$(grep -oE '[0-9]+ failed' <<<"${results}" | awk '{s += $1} END {print s + 0}')"
  got="$(grep -oE '[0-9]+ passed' <<<"${results}" | awk '{s += $1} END {print s + 0}')"
  want="$(grep -rhoE '#\[test\]' "${RS_SRC}/core" | wc -l)"
  echo "visualizer_core: passed ${got}, failed ${failed}, #[test] ${want}"
  echo "visualizer_core: passed ${got}, failed ${failed}, #[test] ${want}" >&3
  [ "${failed}" -eq 0 ]
  [ "${want}" -gt 0 ]
  [ "${got}" -ge "${want}" ]
}

@test "run_cargo_test：fixture 裡一個測試檔失敗時，其他測試檔仍有執行，結束碼仍非 0" {
  local src fixture log
  src="$(rs_stage_src)"
  fixture="${src}/test/fixtures/cargo_partial_fail"
  log="${BATS_TEST_TMPDIR}/cargo_partial_fail.log"
  run run_cargo_test "${fixture}/Cargo.toml" "${log}"
  echo "exit=${status}"
  [ "${status}" -ne 0 ]
  grep -qE '^ *Running tests/a_fails\.rs ' "${log}"
  grep -qE '^test result: FAILED\. 0 passed; 1 failed;' "${log}"
  run every_test_file_ran "${fixture}/tests" "${log}"
  echo "${output}"
  [ "${status}" -eq 0 ]
}
