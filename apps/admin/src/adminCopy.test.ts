// @vitest-environment node
import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';

type Tree = { [key: string]: string | Tree };

/** Every namespace of Admin (CONTRATTO §13); the ones whose task has not landed yet are skipped. */
const NAMESPACES = ['admin', 'alist', 'ainstall', 'aserver', 'apeople', 'akeys'];
const localesDir = fileURLToPath(new URL('../../../packages/i18n/src/locales/', import.meta.url));

function strings(tree: Tree, path = ''): [string, string][] {
  return Object.entries(tree).flatMap(([k, v]) => (typeof v === 'string' ? [[`${path}${k}`, v] as [string, string]] : strings(v, `${path}${k}.`)));
}

const files = ['it', 'en'].flatMap((lang) =>
  NAMESPACES.map((ns) => [lang, ns, join(localesDir, lang, `${ns}.json`)] as const).filter(([, , file]) => existsSync(file)),
);

describe('Admin copy', () => {
  it('has at least the shell namespace', () => {
    expect(files.some(([, ns]) => ns === 'admin')).toBe(true);
  });

  it.each(files)('uses typographic apostrophes in %s/%s', (_lang, _ns, file) => {
    const tree = JSON.parse(readFileSync(file, 'utf8')) as Tree;
    expect(strings(tree).filter(([, v]) => v.includes("'"))).toEqual([]);
  });
});
