#!/bin/bash
set -euo pipefail
umask 077
D=/etc/photorelay
if [[ -e "$D" ]] || id photoin 2>/dev/null || id photorelay 2>/dev/null; then echo 'Account or installation already exists'; exit 1; fi
useradd --system --user-group --no-create-home --home-dir /nonexistent --shell /usr/sbin/nologin photorelay
useradd --system --user-group --groups photorelay --no-create-home --home-dir /etc/photorelay --shell /bin/sh --password '*' photoin
install -d -m755 /opt/photorelay "$D"
install -d -m750 -g photorelay "$D/allowed"
install -m755 approve.sh /opt/photorelay/
install -m644 sshd_config "$D/"
install -m644 *.service *.timer /etc/systemd/system/
install -m644 /dev/null "$D/phone.pub"
ssh-keygen -q -t ed25519 -N '' -f "$D/host_key"
ssh-keygen -lf "$D/host_key.pub"
mkdir -p /run/sshd
/usr/sbin/sshd -t -f "$D/sshd_config"
cd "$D"
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -days 3650 -keyout ca.key -out ca.pem -subj /CN=PhotoRelay-CA -addext basicConstraints=critical,CA:TRUE -addext keyUsage=critical,keyCertSign,cRLSign
openssl x509 -in ca.pem -outform DER -out ca.der
openssl req -new -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -keyout tmp.key -out server.csr -subj /CN=pi.local
openssl pkcs8 -topk8 -nocrypt -in tmp.key -outform DER -out device.key
rm tmp.key
printf 'basicConstraints=critical,CA:FALSE\nsubjectAltName=DNS:pi.local\nextendedKeyUsage=serverAuth\nkeyUsage=digitalSignature\n' >server.ext
openssl x509 -req -in server.csr -CA ca.pem -CAkey ca.key -CAcreateserial -days 1825 -extfile server.ext -outform DER -out device.der
chown photorelay:root device.key
chown root:photorelay device.der ca.der
chmod 640 device.der device.key ca.der
printf 'basicConstraints=critical,CA:FALSE\nextendedKeyUsage=clientAuth\nkeyUsage=digitalSignature\n' >client.ext
systemctl daemon-reload


