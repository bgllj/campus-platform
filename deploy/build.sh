#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
rev=$(git rev-parse HEAD)
[[ -z $(git status --porcelain --untracked-files=normal) ]] || { echo '构建请使用干净检出'; exit 1; }
version=$(sed -n 's/^RELEASE=//p' .env.production.example)
for item in backend:api frontend:web; do
  name=ca-${item#*:}
  docker build --label "org.opencontainers.image.revision=$rev" -f "${item%:*}/Dockerfile" \
    -t "$name:$version" -t "$name:$rev" .
  docker image inspect "$name:$rev" --format '{{.Id}}'
done
