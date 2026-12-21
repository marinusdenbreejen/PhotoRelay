#!/bin/bash
set -euo pipefail
umask 077
csr=$(realpath "$1")
out=$(mktemp)
trap 'rm -f "$out"' EXIT
cd /etc/photorelay
openssl x509 -req -in "$csr" -CA ca.pem -CAkey ca.key -days 1095 -extfile client.ext -outform DER -out "$out"
hash=$(sha256sum "$out" | cut -d' ' -f1)
touch "allowed/$hash"
base64 -w0 "$out"; echo
base64 -w0 ca.der; echo
