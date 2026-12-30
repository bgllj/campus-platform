#!/usr/bin/env bash
source "$(dirname "$0")/common.sh"
folder=deploy/private/backups
mkdir -p "$folder"
name="campus-$(date -u +%Y%m%dT%H%M%SZ)-$$.dump"
tmp=$(mktemp "$folder/.partial.XXXXXXXX")
trap 'rm -f -- "$tmp"' EXIT
dc exec -T db pg_dump -U postgres -Fc --no-owner --no-acl campus_live >"$tmp"
dc exec -T db pg_restore --exit-on-error -f /dev/null <"$tmp"
mv "$tmp" "$folder/$name"
(cd "$folder" && sha256sum "$name" >"$name.sha256" && sha256sum -c "$name.sha256" >&2)
printf '%s\n' "$folder/$name"
find "$folder" -maxdepth 1 -type f \( -name 'campus-*.dump' -o -name 'campus-*.dump.sha256' \) -mtime +13 -delete
