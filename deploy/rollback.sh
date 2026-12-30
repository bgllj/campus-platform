#!/usr/bin/env bash
set -eu
[[ ${2:-} == --schema-compatible ]] || { echo '先核对迁移与应用兼容性'; exit 2; }
exec bash "$(dirname "$0")/update.sh" "${1:?指定旧版本}" compatible-only
