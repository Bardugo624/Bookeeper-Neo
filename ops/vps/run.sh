#!/usr/bin/env bash
# Executed on the VPS by .github/workflows/vps-ops.yml. Makes a new setup code: the public log shows it only encrypted.
set -euo pipefail

pub=$(mktemp)
trap 'rm -f "$pub"' EXIT
cat > "$pub" <<'PEM'
-----BEGIN PUBLIC KEY-----
MIIBojANBgkqhkiG9w0BAQEFAAOCAY8AMIIBigKCAYEAvR7ceOa+cS2T9TVRFyRx
rOv48loyLUdcKiGr9Ar/SNw10eXj5Hqj7X4C8Rj8b0gAgVgf/EiTCtuPzImhOhDq
Jmf4skfLZx/AU8CuEwK493zQMB22+q0KgFk0ziz8pZfM/C59kng1H2loeNYlMjlX
TW9NA2BAeGVd1LoNzKFkz13li91DTCWjuLjDHUu9v7OMKAkq97x4MJVo4FcwhiLN
UBHU9BzahWYutwCURoIgxyAYXIcP0TMka0OBBOZ6uF9IP2HGhMHrvHf1r9piXAUx
ZmuSulJf5gO57uLBsF57I3iysxKgOUbxtHceMp5zvNpZSLHf2FHNiKmIz3VQSIBZ
ptvXQ3aNmwSljQXzYu3khnPTng166j0RQoqhIEm50+rsw8++nUVFgnBlWrc3OIaX
QBa04fmoFno/tunx3xdsdGAijYxcsYSZQ746dBb8bW2iqUpdo8eToz2R/9jLRdSe
JMB4DvQCBSPoMYIzwl53CfiQ/yDXSOhC+lMCTb+1mRnhAgMBAAE=
-----END PUBLIC KEY-----
PEM

code=$(docker exec bookeeper bookeeper-server setup-code | sed -n 's/^Codice di setup: //p')
[ -n "$code" ] || { echo "setup code: none"; exit 1; }
printf '%s' "$code" | openssl pkeyutl -encrypt -pubin -inkey "$pub" -pkeyopt rsa_padding_mode:oaep -pkeyopt rsa_oaep_md:sha256 | base64 -w0 | sed 's/^/setup code (encrypted): /'
echo
