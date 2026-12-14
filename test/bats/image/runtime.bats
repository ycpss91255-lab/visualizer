#!/usr/bin/env bats

load test_helper

RUNTIME_TAG="${RS_SPEC_REPO}:runtime"
BUILDER_TAG="${RS_SPEC_REPO}:builder"

setup_file() {
  rs_build_once runtime "${RUNTIME_TAG}"
  rs_build_once builder "${BUILDER_TAG}"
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

@test "runtime 映像提供 node_ros 編入的每個 ROS 介面套件的 typesupport_c 與 generator_c 函式庫" {
  local pkgs
  run rs_build_status "${BUILDER_TAG}"
  [ "${output}" = "0" ] || { rs_build_log "${BUILDER_TAG}" | tail -40; false; }
  pkgs="$(docker run --rm --entrypoint /bin/bash "${BUILDER_TAG}" -c \
    'find /build_ws/build -path "*/ros-env/*/out/interfaces.rs" -exec grep -hoE "^pub mod [a-z0-9_]+" {} + | cut -d" " -f3 | sort -u')"
  echo "ros-env packages: ${pkgs//$'\n'/ }"
  [ -n "${pkgs}" ]
  # shellcheck disable=SC2016
  run rs_in "${RUNTIME_TAG}" -e "PKGS=${pkgs//$'\n'/ }" -- '
    source /opt/app/install/setup.bash
    for p in ${PKGS}; do
      for k in rosidl_typesupport_c rosidl_generator_c; do
        found=""
        for d in ${LD_LIBRARY_PATH//:/ }; do [ -e "${d}/lib${p}__${k}.so" ] && found=1; done
        [ -n "${found}" ] || echo "missing lib${p}__${k}.so"
      done
    done
    true'
  echo "${output:-<all present>}"
  [ "${status}" -eq 0 ]
  [ -z "${output}" ]
}
