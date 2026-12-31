#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
umask 077
set -C
{
  echo RELEASE=0.13.0
  for key in POSTGRES_PASSWORD OWNER_PASSWORD APP_PASSWORD AUTH_SECRET CHAT_EVIDENCE_KEY; do
    value=$(openssl rand -hex 32)
    printf '%s=%s\n' "$key" "$value"
  done
  grep -E '^(SITE_HOST|SMTP_[A-Z]+)=' .env.production.example
} >.env.production
mkdir -p deploy/private/{tls,acme,backups}
# The parent stays 0700; nginx sees the two bind mounts, not their parent.
chmod 755 deploy/private/{tls,acme}
