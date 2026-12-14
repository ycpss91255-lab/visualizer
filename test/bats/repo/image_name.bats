#!/usr/bin/env bats

setup() {
  load test_helper
  TOML="${RS_SRC}/setup.toml"
}

image_rules() {
  yq -p toml -oy '.image.rules[].rule' "${TOML}"
}

@test "setup.toml's first [[image.rules]] rule is @basename" {
  local first
  first="$(yq -p toml -oy '.image.rules[0].rule // ""' "${TOML}")"
  echo "first rule: ${first:-no rule}"
  [ "${first}" = "@basename" ]
}

@test "setup.toml has no string: image rule" {
  local hits
  hits="$(image_rules | grep '^string:' || true)"
  [ -z "${hits}" ] || { echo "string: rules: ${hits}"; return 1; }
}

@test "setup.toml image rules are @basename, prefix:docker_, suffix:_ws in the template's order" {
  local got
  got="$(image_rules | paste -sd ' ')"
  echo "rules: ${got}"
  [ "${got}" = "@basename prefix:docker_ suffix:_ws" ]
}
