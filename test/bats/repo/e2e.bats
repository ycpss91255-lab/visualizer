#!/usr/bin/env bats

setup() {
  load test_helper
  cd "${RS_SRC}"
  fixtures=test/fixtures/e2e
}

@test "just --list includes the top-level e2e recipe" {
  run just --list
  [ "${status}" -eq 0 ]
  grep -Eq '^[[:space:]]+e2e([[:space:]]|$)' <<<"${output}"
}

@test "all six example messages share a nonempty request_id" {
  local port file id request=""
  for port in frame segmentation mask_comparisons object_geometries object_poses pose_comparisons; do
    file="example/${port}.yaml"
    [ -s "${file}" ] || { echo "missing or empty ${file}"; return 1; }
    id="$(yq -e '.header.request_id' "${file}")"
    [ -n "${id}" ]
    request="${request:-${id}}"
    [ "${id}" = "${request}" ]
  done
}

@test "example/expected.tsv maps unique entity paths to row counts" {
  [ -s example/expected.tsv ]
  awk -F '\t' 'NF != 2 || $1 == "" || seen[$1]++ || $2 !~ /^[0-9]+$/ { exit 1 }' example/expected.tsv
}

@test "example files total less than 64 KiB" {
  [ -d example ]
  local bytes
  bytes="$(find example -type f -exec wc -c {} \; | awk '{sum += $1} END {print sum+0}')"
  [ "${bytes}" -lt 65536 ]
}

compare_entities() {
  [ -f script/local/e2e_compare.sh ]
  run bash script/local/e2e_compare.sh "${fixtures}/$1.tsv" "${fixtures}/$2.tsv"
  echo "${output}"
}

assert_report() {
  [ "${#lines[@]}" -eq 3 ]
  grep -Fxq '/image：實際 1／預期 1／容差 0' <<<"${output}"
  grep -Fxq "/image/mask：實際 $1／預期 $2／容差 0" <<<"${output}"
  [ "${lines[2]}" = "E2E $3" ]
}

@test "e2e compares counts by entity regardless of TSV order" {
  compare_entities actual expected
  [ "${status}" -eq 0 ]
  assert_report 2 2 PASS
}

@test "e2e fails when an expected entity is missing from actual" {
  compare_entities short expected
  [ "${status}" -ne 0 ]
  assert_report 0 2 FAIL
}

@test "e2e fails when actual contains an unexpected entity" {
  compare_entities actual short
  [ "${status}" -ne 0 ]
  assert_report 2 0 FAIL
}

@test "e2e fails when an expected row count is changed" {
  compare_entities actual changed
  [ "${status}" -ne 0 ]
  assert_report 2 3 FAIL
}
