#!/usr/bin/env bash
# Validate the exact staged files. Do not rely on x509 -checkhost with -checkend:
# some OpenSSL versions exit after the expiry check without checking the hostname.
set -euo pipefail
site=${1:?指定站点域名}
chain=${2:?指定完整证书链}
key=${3:?指定对应私钥}
openssl x509 -in "$chain" -noout -checkend 86400
openssl verify -purpose sslserver -verify_hostname "$site" -untrusted "$chain" "$chain"
cert_pub=$(openssl x509 -in "$chain" -noout -pubkey)
key_pub=$(openssl pkey -in "$key" -passin pass: -pubout)
[[ -n $cert_pub && $cert_pub == "$key_pub" ]] || { echo '证书与私钥不匹配' >&2; exit 1; }
