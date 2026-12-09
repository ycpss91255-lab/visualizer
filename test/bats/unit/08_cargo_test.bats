#!/usr/bin/env bats
# The workspace's Rust tests (cargo test) run in the gate: `just test` runs
# this suite in the devel-test image. Offline (CARGO_NET_OFFLINE, crates
# pre-fetched in the image), on the writable staged copy of the repo.
#
# Besides exit 0, the node_ros library's unit tests must actually have run:
# a passing `cargo test` that ran 0 tests of node_ros would hide them.

setup_file() {
  load test_helper
  local src rc=0
  src="$(rs_stage_src)"
  cargo test --workspace --locked --manifest-path "${src}/Cargo.toml" \
    >"${RS_WS}/cargo_test.log" 2>&1 || rc=$?
  echo "${rc}" >"${RS_WS}/cargo_test.status"
}

setup() {
  load test_helper
  LOG="${RS_WS}/cargo_test.log"
}

@test "cargo test --workspace --locked passes (offline)" {
  local rc
  rc="$(cat "${RS_WS}/cargo_test.status")"
  echo "exit=${rc}"
  [ "${rc}" -eq 0 ] || { tail -n 80 "${LOG}"; false; }
}

@test "cargo test ran node_ros library unit tests (more than 0 passed)" {
  # The "test result" line that follows the node_ros lib test binary
  # (Running unittests src/lib.rs (.../deps/node_ros-<hash>)).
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
  # The core's tests run in the gate too (they replace the interim CI).
  local f name missing=""
  for f in "${RS_SRC}"/core/tests/*.rs; do
    name="$(basename "${f}")"
    grep -qE "^ *Running tests/${name} " "${LOG}" || missing+=" ${name}"
  done
  [ -z "${missing}" ] || { echo "not run:${missing}"; grep -E '^ *Running ' "${LOG}"; false; }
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
