#!/usr/bin/env bash
# 证书更新钩子：只复制本站证书，拒绝从其他域名更新。
source "$(dirname "$0")/common.sh"
site=$(get SITE_HOST)
lineage=/etc/letsencrypt/live/$site
[[ ${RENEWED_LINEAGE:-$lineage} == "$lineage" ]] || exit 0
openssl x509 -checkend 86400 -checkhost "$site" -noout -in "$lineage/fullchain.pem"
install -o root -g 101 -m 0640 "$lineage/privkey.pem" deploy/private/tls/privkey.pem.new
install -m 0644 "$lineage/fullchain.pem" deploy/private/tls/fullchain.pem.new
mv deploy/private/tls/privkey.pem{.new,}
mv deploy/private/tls/fullchain.pem{.new,}
if [[ -n $(dc ps -q web) ]]; then
  dc exec -T web nginx -t -c /tmp/nginx.conf
  dc exec -T web nginx -c /tmp/nginx.conf -s reload
fi
