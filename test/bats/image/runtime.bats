#!/usr/bin/env bats

load test_helper

RUNTIME_TAG="${RS_SPEC_REPO}:runtime"

setup_file() {
  rs_build_once runtime "${RUNTIME_TAG}"
}

@test "runtime stage 能建置" {
  run rs_build_status "${RUNTIME_TAG}"
  [ "${output}" = "0" ] || { rs_build_log "${RUNTIME_TAG}" | tail -40; false; }
}

@test "runtime 映像內沒有 cargo、rustc 與 Rust 工具鏈目錄" {
  # shellcheck disable=SC2016
  run rs_in "${RUNTIME_TAG}" -- '
    for b in cargo rustc rustup; do command -v "${b}" && echo "found ${b}"; done
    for d in /opt/rust "${CARGO_HOME:-/nonexistent}" "${RUSTUP_HOME:-/nonexistent}"; do [ -e "${d}" ] && echo "found ${d}"; done
    true'
  echo "${output:-<no Rust toolchain>}"
  [ "${status}" -eq 0 ]
  [ -z "${output}" ]
}
