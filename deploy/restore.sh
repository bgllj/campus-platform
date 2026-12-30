#!/usr/bin/env bash
source "$(dirname "$0")/common.sh"
archive=${1:?指定可信 dump 文件}
target=${2:?指定全新 restore_ 开头的库名}
[[ $target =~ ^restore_[a-z0-9_]{1,40}$ && -s $archive && -s $archive.sha256 ]] || exit 2
read -r digest _ <"$archive.sha256"
[[ $digest =~ ^[a-f0-9]{64}$ && $(sha256sum <"$archive") == "$digest "* ]] || { echo '校验失败'; exit 1; }
dc exec -T db createdb -U postgres -T template0 -O ca_owner "$target"
echo "REVOKE ALL ON DATABASE $target FROM PUBLIC;" | pg "$target"
dc exec -T db pg_restore --single-transaction --no-owner --no-acl -U ca_owner -d "$target" <"$archive"
pg "$target" <deploy/grants.sql
echo 'ANALYZE; SELECT version,success FROM _sqlx_migrations ORDER BY version;' | pg "$target"
echo '仅恢复至新库，未授予运行账号连接权限，未切换流量。'
