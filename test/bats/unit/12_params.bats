#!/usr/bin/env bats

SHOW_KEYS=(image masks boxes mask_comparisons point_clouds centers planes poses pose_comparisons)
STRING_KEYS=(serve.bind_ip serve.public_host serve.memory_limit record.dir timeline.name)
INT_KEYS=(serve.web_port serve.grpc_port timeline.capacity)
FLOAT_KEYS=(style.plane_half_size style.axis_length)
SECTIONS=(serve record timeline show style)

setup() {
  load test_helper
  load node_helper
  REPO_CONFIG="${RS_SRC}/config/visualizer.param.yaml"
  SCHEMA="${RS_SRC}/schema/visualizer.schema.json"
  PS="${RS_SRC}/script/lint/param_schema.sh"
  BOOL_KEYS=(record.enabled)
  local k
  for k in "${SHOW_KEYS[@]}"; do BOOL_KEYS+=("show.${k}"); done
  SETTING_KEYS=("${STRING_KEYS[@]}" "${INT_KEYS[@]}" "${FLOAT_KEYS[@]}" "${BOOL_KEYS[@]}")
}

schema_check() {
  run "${PS}" "$1" "${SCHEMA}"
  echo "exit=${status}"
  echo "${output}"
}

has_key() {
  python3 -c '
import sys, yaml
v = yaml.safe_load(open(sys.argv[1]))["/**"]["ros__parameters"]
for k in sys.argv[2].split("."):
    if not isinstance(v, dict) or k not in v:
        sys.exit(1)
    v = v[k]
' "$1" "$2"
}

require_base() {
  local k
  for k in "$@"; do
    has_key "${REPO_CONFIG}" "${k}" || { echo "repo param file has no ${k}"; return 1; }
  done
  run "${PS}" "${REPO_CONFIG}" "${SCHEMA}"
  [ "${status}" -eq 0 ] || { echo "repo param file does not pass the schema:"; echo "${output}"; return 1; }
}

expect_reject() {
  local key="$1" value="$2" name="$3" f
  f="${BATS_TEST_TMPDIR}/reject_${BATS_TEST_NUMBER}_${RANDOM}.param.yaml"
  param_edit "${REPO_CONFIG}" "${f}" "${key}" "${value}"
  schema_check "${f}"
  [ "${status}" -eq 1 ] || { echo "schema accepted ${key}: ${value}"; return 1; }
  grep -qF "${name}" <<<"${output}" || { echo "schema error for ${key}: ${value} does not name ${name}"; return 1; }
}

expect_accept() {
  local key="$1" value="$2" f
  f="${BATS_TEST_TMPDIR}/accept_${BATS_TEST_NUMBER}_${RANDOM}.param.yaml"
  param_edit "${REPO_CONFIG}" "${f}" "${key}" "${value}"
  schema_check "${f}"
  [ "${status}" -eq 0 ] || { echo "schema rejected ${key}: ${value}"; return 1; }
}

check_example_values() {
  python3 -c '
import ipaddress, re, sys, yaml

def walk(v, path):
    if isinstance(v, dict):
        for k, x in v.items():
            yield from walk(x, path + [str(k)])
    elif isinstance(v, list):
        for i, x in enumerate(v):
            yield from walk(x, path + [str(i)])
    else:
        yield ".".join(path), v

allowed_ips = {ipaddress.ip_address("0.0.0.0"), ipaddress.ip_address("127.0.0.1"),
               ipaddress.ip_address("::"), ipaddress.ip_address("::1")}
example_suffixes = (".example", ".test", ".invalid", ".localhost",
                    "example.com", "example.net", "example.org")

p = yaml.safe_load(open(sys.argv[1]))["/**"]["ros__parameters"]
bad = []
for key, value in walk(p, []):
    text = str(value)
    for m in re.findall(r"(?<![\w.])(?:\d{1,3}\.){3}\d{1,3}(?![\w.])", text):
        try:
            ip = ipaddress.ip_address(m)
        except ValueError:
            continue
        if ip not in allowed_ips:
            bad.append("%s: %s looks like a deployment address" % (key, m))
    if re.search(r"(^|[\s/])(/home/|/root/|/Users/|~[A-Za-z])", text):
        bad.append("%s: %r looks like a personal path" % (key, text))

serve = p.get("serve", {}) if isinstance(p.get("serve"), dict) else {}
host = serve.get("public_host")
if host is None:
    bad.append("serve.public_host is missing")
else:
    h = str(host)
    try:
        ok = ipaddress.ip_address(h) in allowed_ips
    except ValueError:
        ok = h == "localhost" or h.endswith(example_suffixes)
    if not ok:
        bad.append("serve.public_host: %r is not localhost or an example host" % (h,))

record = p.get("record", {}) if isinstance(p.get("record"), dict) else {}
rdir = record.get("dir")
if rdir is None:
    bad.append("record.dir is missing")
elif not str(rdir).startswith("/"):
    bad.append("record.dir: %r is not an absolute example path" % (rdir,))

if bad:
    sys.exit("\n".join(bad))
' "$1"
}

example_fixture() {
  local f="${BATS_TEST_TMPDIR}/example_${RANDOM}.param.yaml"
  printf '/**:\n  ros__parameters:\n    serve:\n      bind_ip: "%s"\n      public_host: "%s"\n    record:\n      dir: "%s"\n' \
    "$1" "$2" "$3" >"${f}"
  echo "${f}"
}

@test "repo param file sets every core setting (serve, record, timeline, show, style)" {
  [ -f "${REPO_CONFIG}" ] || { echo "missing config/visualizer.param.yaml"; false; }
  local k missing=()
  for k in "${SETTING_KEYS[@]}"; do
    has_key "${REPO_CONFIG}" "${k}" || missing+=("${k}")
  done
  echo "missing: ${missing[*]}"
  [ "${#missing[@]}" -eq 0 ]
}

@test "repo param file: setting types match the core structs" {
  run python3 -c '
import sys, yaml
p = yaml.safe_load(open(sys.argv[1]))["/**"]["ros__parameters"]
want = {"str": str, "int": int, "float": float, "bool": bool}
bad = []
for spec in sys.argv[2:]:
    key, kind = spec.split("=")
    v = p
    for k in key.split("."):
        v = v.get(k) if isinstance(v, dict) else None
    ok = isinstance(v, want[kind]) and not (kind == "int" and isinstance(v, bool))
    if not ok:
        bad.append("%s = %r, want %s" % (key, v, kind))
if bad:
    sys.exit("\n".join(bad))
' "${REPO_CONFIG}" \
    $(printf '%s=str ' "${STRING_KEYS[@]}") \
    $(printf '%s=int ' "${INT_KEYS[@]}") \
    $(printf '%s=float ' "${FLOAT_KEYS[@]}") \
    $(printf '%s=bool ' "${BOOL_KEYS[@]}")
  echo "${output}"
  [ "${status}" -eq 0 ]
}

@test "repo param file: serve.web_port is 9090 and serve.grpc_port is 9876" {
  local web grpc
  web="$(param_get "${REPO_CONFIG}" serve.web_port)" || { echo "missing serve.web_port"; return 1; }
  grpc="$(param_get "${REPO_CONFIG}" serve.grpc_port)" || { echo "missing serve.grpc_port"; return 1; }
  echo "web_port=[${web}] grpc_port=[${grpc}]"
  [ "${web}" = 9090 ]
  [ "${grpc}" = 9876 ]
}

@test "repo param file: timeline.name is request" {
  local got
  got="$(param_get "${REPO_CONFIG}" timeline.name)" || { echo "missing timeline.name"; return 1; }
  echo "timeline.name=[${got}]"
  [ "${got}" = request ]
}

@test "repo param file: every show.* switch is on and record.enabled is off" {
  local k got
  for k in "${SHOW_KEYS[@]}"; do
    got="$(param_get "${REPO_CONFIG}" "show.${k}")" || { echo "missing show.${k}"; return 1; }
    echo "show.${k}=[${got}]"
    [ "${got}" = True ] || return 1
  done
  got="$(param_get "${REPO_CONFIG}" record.enabled)" || { echo "missing record.enabled"; return 1; }
  echo "record.enabled=[${got}]"
  [ "${got}" = False ]
}

@test "repo param file: record.dir is /tmp/visualizer and record.path is gone" {
  local got
  got="$(param_get "${REPO_CONFIG}" record.dir)" || { echo "missing record.dir"; return 1; }
  echo "record.dir=[${got}]"
  [ "${got}" = /tmp/visualizer ]
  ! has_key "${REPO_CONFIG}" record.path || { echo "record.path is still set"; return 1; }
}

@test "repo param file holds example values only (no private IP, real host name or personal path)" {
  run check_example_values "${REPO_CONFIG}"
  echo "exit=${status}"
  echo "${output}"
  [ "${status}" -eq 0 ]
}

@test "example-value check: accepts localhost, 127.0.0.1 and example host names" {
  local h f
  for h in localhost 127.0.0.1 viewer.example demo.example.com; do
    f="$(example_fixture 0.0.0.0 "${h}" /tmp/visualizer)"
    run check_example_values "${f}"
    echo "public_host ${h}: exit=${status} ${output}"
    [ "${status}" -eq 0 ] || return 1
  done
}

@test "example-value check: rejects private, CGNAT and public IPs anywhere in the file" {
  local ip f
  for ip in 10.0.0.5 172.16.3.4 192.168.1.20 100.64.0.1 169.254.1.1 8.8.8.8; do
    f="$(example_fixture 0.0.0.0 "${ip}" /tmp/visualizer)"
    run check_example_values "${f}"
    echo "public_host ${ip}: exit=${status} ${output}"
    [ "${status}" -ne 0 ] || return 1
    grep -qF "${ip}" <<<"${output}" || return 1
    f="$(example_fixture "${ip}" localhost /tmp/visualizer)"
    run check_example_values "${f}"
    echo "bind_ip ${ip}: exit=${status} ${output}"
    [ "${status}" -ne 0 ] || return 1
  done
}

@test "example-value check: rejects a real-looking host name as public_host" {
  local h f
  for h in robot-lab-01 viewer.company.com; do
    f="$(example_fixture 0.0.0.0 "${h}" /tmp/visualizer)"
    run check_example_values "${f}"
    echo "public_host ${h}: exit=${status} ${output}"
    [ "${status}" -ne 0 ] || return 1
    grep -qF public_host <<<"${output}" || return 1
  done
}

@test "example-value check: accepts /tmp/visualizer as record.dir" {
  local f
  f="$(example_fixture 0.0.0.0 localhost /tmp/visualizer)"
  run check_example_values "${f}"
  echo "exit=${status} ${output}"
  [ "${status}" -eq 0 ]
}

@test "example-value check: rejects relative and home-directory record dirs" {
  local p f
  for p in /home/someone/rec /root/rec '~/rec' '~someone/rec' recordings ./recordings; do
    f="$(example_fixture 0.0.0.0 localhost "${p}")"
    run check_example_values "${f}"
    echo "record.dir ${p}: exit=${status} ${output}"
    [ "${status}" -ne 0 ] || return 1
    grep -qF record.dir <<<"${output}" || return 1
  done
}

@test "schema accepts the repo param file" {
  [ -f "${SCHEMA}" ] || { echo "missing schema/visualizer.schema.json"; false; }
  require_base "${SETTING_KEYS[@]}"
}

@test "schema requires every core setting and names the missing one" {
  require_base "${SETTING_KEYS[@]}"
  local k f
  for k in "${SETTING_KEYS[@]}"; do
    f="${BATS_TEST_TMPDIR}/no_${k//./_}.param.yaml"
    param_edit "${REPO_CONFIG}" "${f}" "${k}"
    schema_check "${f}"
    [ "${status}" -eq 1 ] || { echo "schema accepted the file without ${k}"; return 1; }
    grep -qF "${k##*.}" <<<"${output}" || { echo "schema error does not name ${k##*.}"; return 1; }
  done
}

@test "schema rejects web_port and grpc_port outside 1..65535 or not an integer" {
  require_base serve.web_port serve.grpc_port
  local k v
  for k in web_port grpc_port; do
    for v in 0 -1 65536 70000 2.5 '"9090"'; do
      expect_reject "serve.${k}" "${v}" "${k}" || return 1
    done
  done
}

@test "schema accepts web_port and grpc_port at 1 and 65535" {
  require_base serve.web_port serve.grpc_port
  local k v
  for k in web_port grpc_port; do
    for v in 1 65535; do
      expect_accept "serve.${k}" "${v}" || return 1
    done
  done
}

@test "schema rejects zero, negative or non-numeric Style3D sizes" {
  require_base "${FLOAT_KEYS[@]}"
  local k v
  for k in "${FLOAT_KEYS[@]}"; do
    for v in 0 0.0 -0.1 -1 '"0.1"'; do
      expect_reject "${k}" "${v}" "${k##*.}" || return 1
    done
  done
}

@test "schema rejects timeline.capacity below 1 or not an integer" {
  require_base timeline.capacity
  local v
  for v in 0 -1 -100 2.5 '"100"'; do
    expect_reject timeline.capacity "${v}" capacity || return 1
  done
}

@test "schema rejects negative or malformed memory_limit and accepts the forms rerun parses" {
  require_base serve.memory_limit
  local v failed=()
  for v in '"-25%"' '"-1GB"' '"150%"' '""' '"lots"' 25 \
    '"512"' '"1.5"' '"1KB"' '"1.5B"' '"0"' '"0%"'; do
    expect_reject serve.memory_limit "${v}" memory_limit || failed+=("reject ${v}")
  done
  for v in '"unlimited"' '"25%"' '"100%"' '"512B"' '"2kB"' '"2GB"' '"512MiB"' '"1.5GiB"'; do
    expect_accept serve.memory_limit "${v}" || failed+=("accept ${v}")
  done
  echo "wrong: ${failed[*]}"
  [ "${#failed[@]}" -eq 0 ]
}

@test "schema rejects non-boolean show.* and record.enabled" {
  require_base "${BOOL_KEYS[@]}"
  local k
  for k in "${BOOL_KEYS[@]}"; do
    expect_reject "${k}" '"true"' "${k##*.}" || return 1
    expect_reject "${k}" 1 "${k##*.}" || return 1
  done
}

@test "schema rejects empty bind_ip, public_host, record.dir and timeline.name" {
  require_base serve.bind_ip serve.public_host record.dir timeline.name
  local k
  for k in serve.bind_ip serve.public_host record.dir timeline.name; do
    expect_reject "${k}" '""' "${k##*.}" || return 1
  done
}

@test "schema accepts an absolute record.dir" {
  require_base record.dir
  local v
  for v in /tmp/visualizer / /var/lib/visualizer /data/rec/; do
    expect_accept record.dir "${v}" || return 1
  done
}

@test "schema rejects a relative or empty record.dir" {
  require_base record.dir
  local v
  for v in recordings recordings/demo ./recordings ../recordings '~/recordings' '"~"' . '""' '" /tmp/visualizer"'; do
    expect_reject record.dir "${v}" dir || return 1
  done
}

@test "schema rejects a non-string record.dir" {
  require_base record.dir
  local v
  for v in 1 true '[/tmp/visualizer]'; do
    expect_reject record.dir "${v}" dir || return 1
  done
}

@test "schema rejects a leftover record.path" {
  require_base record.dir
  expect_reject record.path /tmp/visualizer/visualizer.rrd "'path'"
}

@test "schema rejects an unknown key in every settings section" {
  require_base "${SETTING_KEYS[@]}"
  local s
  for s in "${SECTIONS[@]}"; do
    expect_reject "${s}.bogus_key" 1 bogus_key || return 1
  done
}

@test "schema rejects an unknown top-level parameter" {
  require_base "${SETTING_KEYS[@]}"
  expect_reject bogus_key 1 bogus_key
}
