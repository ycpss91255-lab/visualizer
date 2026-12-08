#!/usr/bin/env bats
# Port names of visualizer (scheduler module contract, rule G8): within one
# module a port name is unique across inputs and outputs together.
# visualizer has input ports only, named by meaning (PORTS in
# node_helper.bash); the template's example port `data` (both an input and
# an output there) is gone.
#
# The port names are the keys under topics.input / topics.output and
# qos.input / qos.output of the repo param file. The YAML is read with a
# loader that rejects duplicate keys (plain PyYAML keeps the last one
# silently). module.toml gets the same check when it is added.

setup() {
  load test_helper
  load node_helper
  REPO_CONFIG="${RS_SRC}/config/visualizer.param.yaml"
}

# check_ports <param file>: exit 0 when the port names are unique across
# inputs and outputs, identifiers ([a-z][a-z0-9_]*), the same set in
# topics.* and qos.*, and no mapping has a duplicate key; else exit 1
# naming the problem. Prints "input: ..." / "output: ...".
check_ports() {
  python3 -c '
import re, sys, yaml

class Strict(yaml.SafeLoader):
    pass

def no_dup(loader, node, deep=False):
    seen = set()
    for k, _ in node.value:
        key = loader.construct_object(k, deep=deep)
        if key in seen:
            raise yaml.constructor.ConstructorError(
                None, None, "duplicate key %r" % (key,), k.start_mark)
        seen.add(key)
    return loader.construct_mapping(node, deep=deep)

Strict.add_constructor(yaml.resolver.BaseResolver.DEFAULT_MAPPING_TAG, no_dup)

try:
    p = yaml.load(open(sys.argv[1]), Loader=Strict)["/**"]["ros__parameters"]
except yaml.YAMLError as e:
    sys.exit("param file: %s" % e)
bad = []
for section in ("topics", "qos"):
    sec = p.get(section, {})
    ins, outs = list(sec.get("input", {})), list(sec.get("output", {}))
    print("%s input: %s" % (section, " ".join(ins)))
    print("%s output: %s" % (section, " ".join(outs)))
    for n in sorted(set(ins) & set(outs)):
        bad.append("%s: port %r is both an input and an output" % (section, n))
    for n in ins + outs:
        if not re.fullmatch(r"[a-z][a-z0-9_]*", str(n)):
            bad.append("%s: port name %r is not [a-z][a-z0-9_]*" % (section, n))
t, q = p.get("topics", {}), p.get("qos", {})
for d in ("input", "output"):
    if sorted(t.get(d, {})) != sorted(q.get(d, {})):
        bad.append("%s ports differ: topics %s, qos %s"
                   % (d, sorted(t.get(d, {})), sorted(q.get(d, {}))))
if bad:
    sys.exit("\n".join(bad))
' "$1"
}

@test "repo param file: port names are unique across inputs and outputs" {
  [ -f "${REPO_CONFIG}" ] || { echo "missing config/visualizer.param.yaml"; false; }
  run check_ports "${REPO_CONFIG}"
  echo "exit=${status}"
  echo "${output}"
  [ "${status}" -eq 0 ]
}

@test "repo param file: the input ports are exactly the contract's six, and there is no output port" {
  [ -f "${REPO_CONFIG}" ] || { echo "missing config/visualizer.param.yaml"; false; }
  run check_ports "${REPO_CONFIG}"
  echo "${output}"
  [ "${status}" -eq 0 ]
  local want
  want="$(printf '%s\n' "${PORTS[@]}" | sort | xargs)"
  [ "$(sed -n 's/^topics input: //p' <<<"${output}" | tr ' ' '\n' | sort | xargs)" = "${want}" ]
  [ -z "$(sed -n 's/^topics output: *//p' <<<"${output}")" ] || { echo "has output ports"; false; }
  [ -z "$(sed -n 's/^qos output: *//p' <<<"${output}")" ] || { echo "has qos.output"; false; }
}

# The checker itself must catch the cases it is for.

@test "check_ports rejects a name that is both an input and an output" {
  local f="${BATS_TEST_TMPDIR}/both.param.yaml"
  cat >"${f}" <<'YAML'
/**:
  ros__parameters:
    topics:
      input:
        data: ~/input/data
      output:
        data: ~/output/data
    qos:
      input:
        data: {reliability: reliable, durability: volatile, history: keep_last, depth: 10}
      output:
        data: {reliability: reliable, durability: volatile, history: keep_last, depth: 10}
YAML
  run check_ports "${f}"
  echo "${output}"
  [ "${status}" -eq 1 ]
  grep -q "'data' is both an input and an output" <<<"${output}"
}

@test "check_ports rejects a duplicate port key" {
  local f="${BATS_TEST_TMPDIR}/dup.param.yaml"
  cat >"${f}" <<'YAML'
/**:
  ros__parameters:
    topics:
      input:
        frame: ~/input/frame
        frame: ~/input/frame2
    qos:
      input:
        frame: {reliability: reliable, durability: volatile, history: keep_last, depth: 10}
YAML
  run check_ports "${f}"
  echo "${output}"
  [ "${status}" -eq 1 ]
  grep -q "duplicate key 'frame'" <<<"${output}"
}

@test "check_ports rejects topics and qos naming different ports" {
  local f="${BATS_TEST_TMPDIR}/mismatch.param.yaml"
  cat >"${f}" <<'YAML'
/**:
  ros__parameters:
    topics:
      input:
        frame: ~/input/frame
    qos:
      input:
        segmentation: {reliability: reliable, durability: volatile, history: keep_last, depth: 10}
YAML
  run check_ports "${f}"
  echo "${output}"
  [ "${status}" -eq 1 ]
  grep -q "input ports differ" <<<"${output}"
}
