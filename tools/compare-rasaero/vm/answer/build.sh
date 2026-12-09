#!/bin/sh
# usage: build.sh <image-index> <product-key> <password>  (run on the Proxmox host; writes /var/lib/vz/template/iso/rasaero-answer.iso)
set -e
IDX=$1; KEY=$2; PW=$3
D=$(dirname "$0"); W=$(mktemp -d)
[ -f "$D/authorized_key.pub" ] || { echo "put your own public key in $D/authorized_key.pub" >&2; exit 1; }
sed -e "s/@@INDEX@@/$IDX/" -e "s/@@KEY@@/$KEY/" -e "s/@@PW@@/$PW/g" "$D/autounattend.xml.in" > "$W/autounattend.xml"
sed -e "s|@@SSHKEY@@|$(cat "$D/authorized_key.pub")|" "$D/firstlogon.ps1" > "$W/firstlogon.ps1"
genisoimage -quiet -J -r -V ANSWER -o /var/lib/vz/template/iso/rasaero-answer.iso "$W"
rm -rf "$W"
