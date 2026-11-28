// @vitest-environment node
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { expect, it } from 'vitest';

const here = dirname(fileURLToPath(import.meta.url));
const MEDIA = /@media\s*\(prefers-reduced-motion:\s*no-preference\)\s*\{/g;

function cssFiles(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return cssFiles(path);
    return name.endsWith('.css') ? [path] : [];
  });
}

/** Splits a stylesheet into the part inside reduced-motion blocks and the part outside. */
function split(css: string): { inside: string; outside: string } {
  let inside = '';
  let outside = '';
  let i = 0;
  MEDIA.lastIndex = 0;
  for (let m = MEDIA.exec(css); m; m = MEDIA.exec(css)) {
    outside += css.slice(i, m.index);
    let depth = 1;
    let j = m.index + m[0].length;
    for (; j < css.length && depth > 0; j++) {
      if (css[j] === '{') depth++;
      else if (css[j] === '}') depth--;
    }
    inside += css.slice(m.index + m[0].length, j - 1);
    i = j;
    MEDIA.lastIndex = j;
  }
  return { inside, outside: outside + css.slice(i) };
}

const files = cssFiles(here);

it('animations_only_move_transform_and_opacity_and_respect_reduced_motion', () => {
  expect(files.length).toBeGreaterThan(0);
  const problems: string[] = [];
  for (const file of files) {
    const name = file.slice(here.length + 1);
    const { inside, outside } = split(readFileSync(file, 'utf8'));
    if (/\b(animation|transition)\b|@keyframes|scroll-behavior/.test(outside)) problems.push(`${name}: motion outside no-preference`);
    for (const m of inside.matchAll(/\btransition(?:-property)?\s*:([^;}]+)/g)) {
      // `visibility` only appears as a zero-duration delay that hides the bar after its fade.
      for (const item of m[1]!.split(',')) {
        const prop = item.trim().split(/\s+/)[0]!;
        if (!['transform', 'opacity', 'visibility', 'none'].includes(prop)) problems.push(`${name}: transition on ${prop}`);
        if (prop === 'visibility' && !/\b0s\b/.test(item)) problems.push(`${name}: visibility transition with a duration`);
      }
    }
    for (const block of inside.matchAll(/@keyframes\s+[\w-]+\s*\{((?:[^{}]*\{[^}]*\})*)\s*\}/g)) {
      for (const decl of block[1]!.matchAll(/([\w-]+)\s*:/g)) {
        if (!['transform', 'opacity'].includes(decl[1]!)) problems.push(`${name}: keyframes animate ${decl[1]}`);
      }
    }
  }
  expect(problems).toEqual([]);
});

const sliderRule = (sel: string) => {
  const css = readFileSync(join(here, 'ui', 'view', 'ProgressSlider.module.css'), 'utf8');
  return new RegExp(`(?:^|\\})\\s*${sel.replace('.', '\\.')}\\s*\\{([^}]*)\\}`).exec(css)?.[1] ?? '';
};

it('rail_does_not_clip_the_ticks', () => {
  expect(sliderRule('.rail')).not.toMatch(/overflow/);
  expect(sliderRule('.fill')).not.toMatch(/radius/);
});

it('fill_clip_has_the_radius', () => {
  expect(sliderRule('.fillClip')).toMatch(/border-radius/);
  expect(sliderRule('.fillClip')).toMatch(/overflow:\s*hidden/);
});

it('every_bk_token_is_defined', () => {
  const tokens = readFileSync(join(here, '..', '..', 'ui', 'src', 'tokens.css'), 'utf8');
  const defined = new Set([...tokens.matchAll(/(--bk-[\w-]+)\s*:/g)].map((m) => m[1]));
  const missing: string[] = [];
  for (const file of files) {
    for (const m of readFileSync(file, 'utf8').matchAll(/var\(\s*(--bk-[\w-]+)/g)) {
      if (!defined.has(m[1]!)) missing.push(`${file.slice(here.length + 1)}: ${m[1]}`);
    }
  }
  expect(missing).toEqual([]);
});
