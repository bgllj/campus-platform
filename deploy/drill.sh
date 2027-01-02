#!/usr/bin/env bash
source "$(dirname "$0")/common.sh"
[[ $project == ca11lab && $(get SITE_HOST) == campus.test && -z ${DOCKER_HOST:-} ]] || exit 2
fingerprint() {
  for t in users activities activity_registrations recruitments team_modules recruitment_revisions team_memberships comments chat_messages tools tool_modules reports case_files audit_events; do
    echo "SELECT '$t', count(*), md5(string_agg(md5(to_jsonb(x)::text),'' ORDER BY md5(to_jsonb(x)::text))) FROM $t x;"
  done | dc exec -T db psql -XAtq -v ON_ERROR_STOP=1 -U postgres -d "$1"
}
original=$(fingerprint campus_live)
archive=$(bash deploy/backup.sh)
target=restore_$(date -u +%Y%m%d%H%M%S)
bash deploy/restore.sh "$archive" "$target"
restored=$(fingerprint "$target")
[[ -n $original && $original == "$restored" ]] || exit 1
printf '%s\n' "$restored" | cut -d'|' -f1,2
printf '14 组行数与内容摘要一致：%s\n' "$target"
