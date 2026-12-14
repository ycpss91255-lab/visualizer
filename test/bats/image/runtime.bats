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

@test "runtime 映像內沒有原始碼：ROS 介面綁定以外沒有 Cargo.toml、*.rs，也沒有本 repo 的 crate" {
  # shellcheck disable=SC2016
  run rs_in "${RUNTIME_TAG}" -- '
    find / -xdev -path "/opt/ros/${ROS_DISTRO}/share/*/rust" -prune -o \( -name Cargo.toml -o -name "*.rs" \) -print 2>/dev/null | head -n 20
    find / -xdev -name Cargo.toml -print0 2>/dev/null |
      xargs -0 -r grep -lE "^name = \"(node_ros|visualizer_core)\"" 2>/dev/null | head -n 20
    true'
  echo "${output:-<no source files>}"
  [ "${status}" -eq 0 ]
  [ -z "${output}" ]
}
