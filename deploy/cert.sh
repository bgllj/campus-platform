#!/usr/bin/env bash
# 证书更新钩子：只复制本站证书，拒绝从其他域名更新。
source "$(dirname "$0")/common.sh"
site=$(get SITE_HOST)
lineage=/etc/letsencrypt/live/$site
[[ ${RENEWED_LINEAGE:-$lineage} == "$lineage" ]] || exit 0
exec 9>deploy/private/cert.lock
flock -n 9 || { echo '另一个证书更新任务正在运行' >&2; exit 1; }
stage=$(mktemp -d deploy/private/tls/.renew.XXXXXXXX)
trap 'rm -f -- "$stage/privkey.pem" "$stage/fullchain.pem"; rmdir "$stage"' EXIT
install -o root -g 101 -m 0640 "$lineage/privkey.pem" "$stage/privkey.pem"
install -m 0644 "$lineage/fullchain.pem" "$stage/fullchain.pem"
bash deploy/check-cert.sh "$site" "$stage/fullchain.pem" "$stage/privkey.pem"
web=$(dc ps -q web)
mv "$stage/privkey.pem" deploy/private/tls/
mv "$stage/fullchain.pem" deploy/private/tls/
if [[ -n $web ]]; then
  dc exec -T web nginx -t -c /tmp/nginx.conf
  dc exec -T web nginx -c /tmp/nginx.conf -s reload
fi
