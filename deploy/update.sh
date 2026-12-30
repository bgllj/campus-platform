#!/usr/bin/env bash
source "$(dirname "$0")/common.sh"
next=${1:?指定已导入的镜像版本}
[[ $next =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[a-z0-9.-]+)?$ && ( $next != "$(get RELEASE)" || ${2:-} == compatible-only ) ]] || exit 2
docker image inspect "ca-api:$next" "ca-web:$next" >/dev/null
bash deploy/backup.sh
previous=$(get RELEASE)
echo "$previous" >deploy/private/previous
export RELEASE=$next
if [[ ${2:-} == compatible-only ]]; then
  dc up -d --no-deps --wait --wait-timeout 120 api web
  check
else
  # Separate process reads the current configuration; override only the release.
  CA_NEXT=$next bash deploy/deploy.sh
fi
sed "s/^RELEASE=.*/RELEASE=$next/" "$file" >"$file.new"
mv "$file.new" "$file"
