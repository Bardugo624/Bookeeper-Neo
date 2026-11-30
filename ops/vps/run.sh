#!/usr/bin/env bash
# Executed on the VPS by .github/workflows/vps-ops.yml. Adds the owner's Bookeeper Admin key for root.
set -eu

key='AAAAC3NzaC1lZDI1NTE5AAAAINAw1/gHZ1L86W76qtF7a3I6TOvbxV6jgMTPVx65VACI'
line="ssh-ed25519 $key bookeeper-admin"
f=/root/.ssh/authorized_keys

sshd -T 2>/dev/null | grep -i -E '^(authorizedkeysfile|permitrootlogin|pubkeyauthentication) ' || true

install -d -m 700 /root/.ssh
touch "$f"
before=$(grep -c . "$f" || true)
if grep -qF "$key" "$f"; then
  echo "admin key: already there"
else
  cp -p "$f" "$f.bak-$(date -u +%Y%m%dT%H%M%SZ)"
  # A last line without its newline would be joined to the new one.
  if [ -s "$f" ] && [ -n "$(tail -c1 "$f")" ]; then echo >> "$f"; fi
  printf '%s\n' "$line" >> "$f"
  echo "admin key: added"
fi
chmod 600 "$f"
echo "keys before: $before, after: $(grep -c . "$f"), admin key lines: $(grep -cF "$key" "$f")"
ssh-keygen -lf <(printf '%s\n' "$line")
