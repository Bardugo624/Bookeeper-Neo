/**
 * The first-invitation link of a server: `https://host[:port]/#/setup?code=XXXX-XXXX-XXXX`
 * (the slash before the `#` is optional). The address is the origin; `null` for any other text.
 */
export function parseSetupLink(text: string): { address: string; code: string } | null {
  const m = /^(https?:\/\/[^\s/#?]+)\/?#\/setup\?(\S*)$/i.exec(text.trim());
  if (!m) return null;
  const code = new URLSearchParams(m[2]).get('code')?.trim();
  // Only a complete code counts: a link typed key by key must not match at `…?code=K`.
  if (!code || !/^[A-Z0-9]{4}(-[A-Z0-9]{4}){2}$/i.test(code)) return null;
  try {
    const url = new URL(m[1]!);
    if (url.hostname === '' || url.username !== '' || url.password !== '') return null;
    return { address: url.origin, code };
  } catch {
    return null;
  }
}
