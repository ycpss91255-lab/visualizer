#!/usr/bin/env bats
# The template's CI, renamed for visualizer (ros_node-rs README
# "從範本建立 node repo" step 2), replacing the interim CI:
#   - .github/workflows/main.yaml: every build-worker call has
#     image_name visualizer, every release-worker call archive_name_prefix
#     visualizer.
#   - no publish-worker call: the shared rust-base image is published by
#     ros_node-rs only.
#   - the interim CI (.github/workflows/ci.yaml) and its image
#     (docker/dev.Dockerfile) are gone; `gate` stays the one required check
#     (exactly one job named gate across the workflows).
#   - every build arg setup.toml sets to a value other than the
#     Dockerfile's ARG default (e.g. RUST_VERSION) reaches the build-worker
#     with the same value: CI builds the image `just build` builds
#     (BASE_IMAGE itself: build_args.bats).

setup() {
  load test_helper
  MAIN="${RS_SRC}/.github/workflows/main.yaml"
}

WORKER_SEL='.jobs | to_entries | map(select((.value.uses // "") | test("^ycpss91255-lab/base/\\.github/workflows/WORKER\\.ya?ml@")))'

# worker_jobs <file> <worker>: job ids that call base's <worker> workflow.
worker_jobs() {
  yq "${WORKER_SEL//WORKER/$2} | .[].key" "$1"
}

@test "main.yaml exists" {
  [ -f "${MAIN}" ] || { echo "missing .github/workflows/main.yaml"; false; }
}

@test "every build-worker call in main.yaml builds image_name visualizer" {
  [ -f "${MAIN}" ] || { echo "missing main.yaml"; false; }
  local job got n=0
  while IFS= read -r job; do
    n=$((n + 1))
    got="$(yq ".jobs.\"${job}\".with.image_name // \"\"" "${MAIN}")"
    echo "job ${job}: image_name=[${got}]"
    [ "${got}" = visualizer ] || return 1
  done < <(worker_jobs "${MAIN}" build-worker)
  [ "${n}" -gt 0 ]
}

@test "every release-worker call in main.yaml has archive_name_prefix visualizer" {
  [ -f "${MAIN}" ] || { echo "missing main.yaml"; false; }
  local job got n=0
  while IFS= read -r job; do
    n=$((n + 1))
    got="$(yq ".jobs.\"${job}\".with.archive_name_prefix // \"\"" "${MAIN}")"
    echo "job ${job}: archive_name_prefix=[${got}]"
    [ "${got}" = visualizer ] || return 1
  done < <(worker_jobs "${MAIN}" release-worker)
  [ "${n}" -gt 0 ]
}

@test "no workflow calls base's publish-worker (the shared image is not ours to publish)" {
  local f jobs
  while IFS= read -r f; do
    jobs="$(worker_jobs "${f}" publish-worker)"
    [ -z "${jobs}" ] || { echo "${f}: publish-worker jobs: ${jobs}"; return 1; }
  done < <(rs_workflow_files)
}

@test "no workflow or file still names the template's image ros_node-rs as ours" {
  local f hits
  while IFS= read -r f; do
    hits="$(yq '.. | select(tag == "!!str") | select(. == "ros_node-rs")' "${f}")"
    [ -z "${hits}" ] || { echo "${f}: ${hits}"; return 1; }
  done < <(rs_workflow_files)
  ! grep -qx 'rule = "string:ros_node-rs"' "${RS_SRC}/setup.toml"
}

@test "the interim CI is gone: no .github/workflows/ci.yaml, no docker/dev.Dockerfile" {
  [ ! -e "${RS_SRC}/.github/workflows/ci.yaml" ] || { echo "still there: .github/workflows/ci.yaml"; false; }
  [ ! -e "${RS_SRC}/docker/dev.Dockerfile" ] || { echo "still there: docker/dev.Dockerfile"; false; }
}

@test "exactly one job across the workflows reports the check gate" {
  local f n=0 c
  while IFS= read -r f; do
    c="$(yq '.jobs | to_entries | map(select((.value.name // .key) == "gate")) | length' "${f}")"
    echo "${f}: ${c}"
    n=$((n + c))
  done < <(rs_workflow_files)
  [ "${n}" -eq 1 ]
}

# arg_default <key>: the default of the Dockerfile's first `ARG <key>=...`
# (quotes removed); empty when there is none.
arg_default() {
  sed -n -E "s/^ARG $1=\"?([^\"]*)\"?\$/\1/p" "${RS_SRC}/Dockerfile" | head -n 1
}

@test "every setup.toml build arg that differs from the Dockerfile default reaches each build-worker call" {
  [ -f "${MAIN}" ] || { echo "missing main.yaml"; false; }
  local key want job got n=0
  while IFS=$'\t' read -r key want; do
    grep -qE "^ARG ${key}(=|$)" "${RS_SRC}/Dockerfile" || continue
    [ "$(arg_default "${key}")" != "${want}" ] || continue
    while IFS= read -r job; do
      n=$((n + 1))
      got="$(yq ".jobs.\"${job}\".with.build_args // \"\" | split(\"\\n\") | map(trim)
        | map(select(test(\"^${key}=\"))) | map(sub(\"^${key}=\"; \"\")) | .[]" "${MAIN}")"
      echo "job ${job}: ${key}=[${got:-<missing>}] setup.toml [${want}]"
      [ "${got}" = "${want}" ] || return 1
    done < <(worker_jobs "${MAIN}" build-worker)
  done < <(yq -p toml -o tsv '.build.args[] | [.key, .value]' "${RS_SRC}/setup.toml")
  [ "${n}" -gt 0 ]
}

@test "gate job 本身執行 just test（CI 跑 cargo test --workspace，含 visualizer_core）" {
  [ -f "${MAIN}" ] || { echo "missing main.yaml"; false; }
  local runs
  runs="$(yq '.jobs | to_entries | map(select((.value.name // .key) == "gate")) | .[].value.steps[].run // ""' "${MAIN}")"
  echo "gate run steps:"; echo "${runs}"
  grep -qE '(^|[;&|[:space:]])just test([[:space:]]|$)' <<<"${runs}"
}

@test "just test 會跑 test/bats/unit（cargo test --workspace 所在的 08_cargo_test.bats）" {
  local t="${RS_SRC}/script/local/test.sh"
  [ -f "${t}" ] || { echo "missing script/local/test.sh"; false; }
  grep -qF 'test/bats/unit' "${t}"
  grep -qF 'cargo test --workspace --locked' "${RS_SRC}/test/bats/unit/08_cargo_test.bats"
}
