#!/usr/bin/env bash
# 仅在空工作区中创建一次回环测试环境，不覆盖现有配置或证书。
set -euo pipefail
cd "$(dirname "$0")/.."
[[ ${CA_PROJECT:-} == ca11lab && ! -e .env.production && ! -e deploy/private && -z ${DOCKER_HOST:-} ]]
case $(docker context inspect --format '{{.Endpoints.docker.Host}}') in unix://*|npipe://*) ;; *) exit 1;; esac
[[ -z $(docker volume ls -q --filter name=ca11lab_pg) ]]
umask 077
bash deploy/configure.sh
sed -i "s/^SITE_HOST=.*/SITE_HOST=campus.test/;s/^SMTP_HOST=.*/SMTP_HOST=smtp.invalid/;s/^SMTP_FROM=.*/SMTP_FROM=qa@campus.invalid/;s/^SMTP_USER=.*/SMTP_USER=test/;s/^SMTP_PASSWORD=.*/SMTP_PASSWORD=$(openssl rand -hex 16)/" .env.production
openssl req -x509 -newkey rsa:2048 -nodes -days 2 -subj /CN=campus.test \
  -addext subjectAltName=DNS:campus.test -keyout deploy/private/tls/privkey.pem -out deploy/private/tls/fullchain.pem
# Use the temporary certificate as the test trust anchor.
cert=deploy/private/tls/fullchain.pem
key=deploy/private/tls/privkey.pem
SSL_CERT_FILE="$cert" bash deploy/check-cert.sh campus.test "$cert" "$key"
if SSL_CERT_FILE="$cert" bash deploy/check-cert.sh other.test "$cert" "$key" >/dev/null 2>&1; then
  echo '错误接受了不匹配的域名' >&2; exit 1
fi
openssl genpkey -algorithm EC -pkeyopt ec_paramgen_curve:P-256 -out deploy/private/other.key
if SSL_CERT_FILE="$cert" bash deploy/check-cert.sh campus.test "$cert" deploy/private/other.key >/dev/null 2>&1; then
  echo '错误接受了不匹配的私钥' >&2; exit 1
fi
# Only synthetic disposable TLS material in a 0700 host directory.
chmod 644 deploy/private/tls/*.pem
export BIND_IP=127.0.0.1 HTTP_PORT=8080 HTTPS_PORT=8443
bash deploy/deploy.sh
curl --noproxy '*' --cacert deploy/private/tls/fullchain.pem --resolve campus.test:8443:127.0.0.1 \
  -fsS https://campus.test:8443/api/v1/health/ready
