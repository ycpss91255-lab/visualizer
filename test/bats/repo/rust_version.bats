#!/usr/bin/env bats

setup() {
  load test_helper
}

workspace_rust_version() {
  yq -p toml -oy '.workspace.package["rust-version"]' "${RS_SRC}/Cargo.toml"
}

workspace_members() {
  yq -p toml -oy '.workspace.members[]' "${RS_SRC}/Cargo.toml"
}

locked_rerun_version() {
  awk '/^name = "rerun"$/ { getline; gsub(/version = |"/, ""); print; exit }' "${RS_SRC}/Cargo.lock"
}

rerun_rust_version_floor() {
  case "$1" in
    0.45.*) echo 1.98 ;;
    *) return 1 ;;
  esac
}

version_ge() {
  [ "$(printf '%s\n%s\n' "$1" "$2" | sort -V | head -n1)" = "$2" ]
}

@test "Cargo.lock pins rerun to a version with a known rust-version floor" {
  local rerun floor
  rerun="$(locked_rerun_version)"
  echo "rerun in Cargo.lock: [${rerun}]"
  [ -n "${rerun}" ]
  floor="$(rerun_rust_version_floor "${rerun}")"
  echo "rust-version floor: [${floor}]"
}

@test "workspace rust-version is 1.98, the floor rerun 0.45 needs" {
  local ws
  ws="$(workspace_rust_version)"
  echo "workspace rust-version: [${ws}]"
  [ "${ws}" = "1.98" ]
}

@test "workspace rust-version is not below the locked rerun's rust-version floor" {
  local ws floor
  ws="$(workspace_rust_version)"
  floor="$(rerun_rust_version_floor "$(locked_rerun_version)")"
  echo "workspace: [${ws}] floor: [${floor}]"
  version_ge "${ws}" "${floor}"
}

@test "workspace rust-version is not below the rust-version in the fetched rerun manifest" {
  local rerun manifest ws need
  rerun="$(locked_rerun_version)"
  manifest="$(find -L "${RS_SRC}/.cargo-home/registry/src" -maxdepth 3 -type f \
    -path "*/rerun-${rerun}/Cargo.toml" 2>/dev/null | head -n1)"
  if [ -z "${manifest}" ]; then
    skip "rerun-${rerun} not fetched into .cargo-home"
  fi
  need="$(yq -p toml -oy '.package["rust-version"]' "${manifest}")"
  ws="$(workspace_rust_version)"
  echo "workspace: [${ws}] rerun-${rerun} needs: [${need}]"
  version_ge "${ws}" "${need}"
}

@test "every workspace member inherits or matches the workspace rust-version" {
  local ws member inherited own failed=0
  ws="$(workspace_rust_version)"
  while IFS= read -r member; do
    inherited="$(yq -p toml -oy '.package["rust-version"].workspace // false' "${RS_SRC}/${member}/Cargo.toml")"
    own="$(yq -p toml -oy '.package["rust-version"] | select(tag == "!!str") // ""' "${RS_SRC}/${member}/Cargo.toml")"
    echo "${member}: inherited=[${inherited}] own=[${own}] workspace=[${ws}]"
    if [ "${inherited}" != "true" ] && [ "${own}" != "${ws}" ]; then
      failed=1
    fi
  done < <(workspace_members)
  [ "${failed}" -eq 0 ]
}
