// @vitest-environment node
import { readFileSync, readdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { LOCALES, t } from '@bookeeper/i18n';

const srcDir = fileURLToPath(new URL('.', import.meta.url));
const files = readdirSync(srcDir, { recursive: true, encoding: 'utf8' }).filter(
  (f) => /\.tsx?$/.test(f) && !/\.test\.tsx?$/.test(f) && !f.includes('scenarios'),
);
const source = (f: string) => readFileSync(join(srcDir, f), 'utf8');

const keys = new Set(
  files.flatMap((f) =>
    [...source(f).matchAll(/['"`]((?:admin|alist|ainstall|aserver|apeople|akeys|common)\.[\w.]+)['"`]/g)].map((m) => m[1]!),
  ),
);

// `t()` returns the key itself for a missing message, so nothing else notices a forgotten key.
it.each(LOCALES.flatMap((l) => [...keys].map((k) => [l, k] as const)))('%s has %s', (locale, key) => {
  expect(t(locale, key)).not.toBe(key);
});

/** The members of a string-literal union of `bridge/types.ts`. */
function union(name: string): string[] {
  const m = new RegExp(`export type ${name} =([^;]*);`).exec(source('bridge/types.ts'));
  return [...(m?.[1] ?? '').matchAll(/'(\w+)'/g)].map((x) => x[1]!);
}

// The keys built at run time: one for each code, headline, problem, action, step and operation.
describe('keys built from the bridge types', () => {
  const dynamic: [string, string, (v: string) => string][] = [
    ['ErrorCode', 'errors', (v) => `admin.errors.${v}`],
    ['HeadlineKey', 'status', (v) => (v === 'working' ? 'admin.status.working.install' : `admin.status.${v}`)],
    ['OpKind', 'status.working', (v) => `admin.status.working.${v}`],
    ['ProblemId', 'problems', (v) => `admin.problems.${v}.title`],
    ['ProblemId', 'problems text', (v) => `admin.problems.${v}.text`],
    ['ActionId', 'actions', (v) => `admin.actions.${v}`],
    ['StepId', 'steps', (v) => `admin.steps.${v}`],
    ['GoogleState', 'google', (v) => `admin.google.${v}`],
    ['Role', 'roles', (v) => `admin.roles.${v}`],
  ];
  it.each(dynamic)('%s has a sentence in %s', (type, _what, key) => {
    const members = union(type);
    expect(members.length).toBeGreaterThan(1);
    for (const locale of LOCALES) {
      for (const member of members) expect(t(locale, key(member), { count: 2 })).not.toBe(key(member));
    }
  });
});
