#!/usr/bin/env bats

VIZ_WEB_PORT=9090
VIZ_GRPC_PORT=9876

setup() {
  load visualizer_helper
  viz_setup
}

teardown() {
  viz_teardown
}

@test "runtime：node_ros 已安裝，含 launch 檔與參數檔" {
  run viz_share
  echo "${output}"
  [ "${status}" -eq 0 ]
  [ -f "${output}/launch/visualizer.launch.xml" ]
  [ -f "${output}/config/visualizer.param.yaml" ]
}

@test "runtime：ros2 run 直接啟動 visualizer，開出 Rerun web 與 gRPC port" {
  local share
  share="$(viz_share)" || { echo "${share}"; return 1; }
  start_node ros2 run node_ros visualizer --ros-args --params-file "${share}/config/visualizer.param.yaml"
  wait_ports "${VIZ_WEB_PORT}" "${VIZ_GRPC_PORT}"
}

@test "runtime：ros2 launch 啟動 visualizer，開出 Rerun web 與 gRPC port" {
  viz_share >/dev/null || { viz_share; return 1; }
  local p
  for p in "${VIZ_WEB_PORT}" "${VIZ_GRPC_PORT}"; do
    ! port_open "${p}" || { echo "port ${p} is already open before launch"; return 1; }
  done
  start_node ros2 launch node_ros visualizer.launch.xml
  wait_ports "${VIZ_WEB_PORT}" "${VIZ_GRPC_PORT}"
}

@test "runtime：node_ros 的執行檔用 ldd 找得到所有共享函式庫" {
  local exe n=0
  for exe in "$(timeout --kill-after=5 60 ros2 pkg prefix node_ros)"/lib/node_ros/*; do
    n=$((n + 1))
    run ldd "${exe}"
    echo "${exe}: ${output}"
    [ "${status}" -eq 0 ]
    if grep -q 'not found' <<<"${output}"; then return 1; fi
  done
  [ "${n}" -gt 0 ]
}
