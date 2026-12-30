#!/bin/sh
set -eu
printf '%s\n' "$SITE_HOST" | grep -Eq '^[a-z0-9][a-z0-9.-]+\.[a-z]+$' || exit 1
envsubst '${SITE_HOST}' </etc/nginx/site.template >/tmp/nginx.conf
exec nginx -c /tmp/nginx.conf -g 'daemon off;'
