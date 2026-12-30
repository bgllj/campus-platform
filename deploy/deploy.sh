#!/usr/bin/env bash
source "$(dirname "$0")/common.sh"
if [[ -n ${CA_NEXT:-} ]]; then export RELEASE=$CA_NEXT; fi
dc config --quiet
dc up -d --wait --wait-timeout 100 db
# Bootstrap roles once. Do not reset existing credentials on redeploy.
pg <<SQL
BEGIN;
SELECT 'CREATE ROLE ca_owner LOGIN PASSWORD ''$(get OWNER_PASSWORD)''' WHERE NOT EXISTS (SELECT FROM pg_roles WHERE rolname='ca_owner') \gexec
SELECT 'CREATE ROLE ca_app LOGIN PASSWORD ''$(get APP_PASSWORD)''' WHERE NOT EXISTS (SELECT FROM pg_roles WHERE rolname='ca_app') \gexec
REVOKE ALL ON DATABASE campus_live FROM PUBLIC;
GRANT CONNECT ON DATABASE campus_live TO ca_owner, ca_app;
REVOKE CREATE ON SCHEMA public FROM PUBLIC;
GRANT USAGE,CREATE ON SCHEMA public TO ca_owner;
COMMIT;
SQL
dc run --rm --no-deps migrate
pg <deploy/grants.sql
dc up -d --wait --wait-timeout 120 api web
check
