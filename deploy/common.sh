#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
umask 077
export MSYS_NO_PATHCONV=1
file=.env.production
[[ -f $file && ! -L $file ]] || { echo '缺少独立生产配置' >&2; exit 1; }
# Never source a dotenv file or inherit workstation database passwords.
unset POSTGRES_PASSWORD OWNER_PASSWORD APP_PASSWORD AUTH_SECRET CHAT_EVIDENCE_KEY SMTP_HOST SMTP_USER SMTP_PASSWORD SMTP_FROM SITE_HOST RELEASE DATABASE_URL
get() { sed -n "s/^$1=//p" "$file"; }
keys=()
for key in POSTGRES_PASSWORD OWNER_PASSWORD APP_PASSWORD AUTH_SECRET CHAT_EVIDENCE_KEY; do
  val=$(get "$key")
  [[ $val =~ ^[a-f0-9]{64}$ && -n ${val//${val:0:1}/} ]] || { echo "检查 $key" >&2; exit 1; }
  for prev in "${keys[@]-}"; do [[ $prev != "$val" ]] || { echo '密钥须相互独立' >&2; exit 1; }; done
  keys+=("$val")
done
[[ $(get SITE_HOST) =~ ^[a-z0-9][a-z0-9.-]+\.[a-z]+$ ]] || { echo '请填写 SITE_HOST' >&2; exit 1; }
project=${CA_PROJECT:-campus-live}
dc() { docker compose -p "$project" --env-file "$file" -f deploy/compose.yaml "$@"; }
pg() { dc exec -T db psql -X -v ON_ERROR_STOP=1 -U postgres -d "${1:-campus_live}"; }
check() {
  dc exec -T api campus-api health
  dc exec -T web nginx -t -c /tmp/nginx.conf
  dc exec -T web sh -ec 'wget --no-check-certificate -q -O /dev/null --header="Host: $SITE_HOST" https://127.0.0.1:8443/api/v1/health/ready'
}
