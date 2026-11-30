#!/usr/bin/env bash
# Executed on the VPS by .github/workflows/vps-ops.yml. Swaps the owner's Bookeeper Admin key for root.
set -eu

old='AAAAC3NzaC1lZDI1NTE5AAAAINAw1/gHZ1L86W76qtF7a3I6TOvbxV6jgMTPVx65VACI'
new='AAAAC3NzaC1lZDI1NTE5AAAAIMsBW3pHipS5+LinI6Y31JBjv8OwJq8YHLKuj02f6ddF'
line="ssh-ed25519 $new bookeeper-admin"
f=/root/.ssh/authorized_keys

install -d -m 700 /root/.ssh
touch "$f"
before=$(grep -c . "$f" || true)
cp -p "$f" "$f.bak-$(date -u +%Y%m%dT%H%M%SZ)"

if grep -qF "$old" "$f"; then
  tmp=$(mktemp "$f.XXXXXX")
  grep -vF "$old" "$f" > "$tmp" || true
  chmod 600 "$tmp"
  mv "$tmp" "$f"
  echo "old admin key: removed"
else
  echo "old admin key: not there"
fi

if grep -qF "$new" "$f"; then
  echo "new admin key: already there"
else
  # A last line without its newline would be joined to the new one.
  if [ -s "$f" ] && [ -n "$(tail -c1 "$f")" ]; then echo >> "$f"; fi
  printf '%s\n' "$line" >> "$f"
  echo "new admin key: added"
fi
chmod 600 "$f"
echo "keys before: $before, after: $(grep -c . "$f"), old key lines: $(grep -cF "$old" "$f"), new key lines: $(grep -cF "$new" "$f")"
ssh-keygen -lf <(printf '%s\n' "$line")
