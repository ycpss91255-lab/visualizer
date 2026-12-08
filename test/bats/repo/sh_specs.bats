#!/usr/bin/env bats
# Runs the POSIX sh spec checks in the gate (test-tools image, repo
# mounted read-only). Each script runs from the repo root, prints
# PASS / FAIL lines and exits non-zero on failure; see the scripts for
# what they check.
#   test/sh/param_default_lint_test.sh script/lint/param_no_default.sh

setup() {
  load test_helper
}

run_spec() {
  cd "${RS_SRC}" || return 1
  run sh "test/sh/$1"
  echo "exit=${status}"
  echo "${output}"
}

@test "param default lint passes its fixtures (test/sh/param_default_lint_test.sh)" {
  run_spec param_default_lint_test.sh
  [ "${status}" -eq 0 ]
}

