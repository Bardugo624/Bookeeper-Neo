import type { FrameLayout } from '../engine/protocol';
import { FONT_STACKS } from './bookCss';

const GENERIC = new Set([
  'serif', 'sans-serif', 'monospace', 'cursive', 'fantasy', 'system-ui', 'ui-serif', 'ui-sans-serif', 'ui-monospace',
  'ui-rounded', 'emoji', 'math', 'fangsong', 'times new roman', 'times',
]);
/** The faces the reader itself puts into every page. */
const OURS = new Set(['lora variable', 'inter variable']);
const NOT_TEXT = new Set(['script', 'style', 'svg', 'img', 'video', 'code', 'pre', 'kbd', 'samp', 'tt']);
const MARK = 'data-bk-fallback-font';

const names = (family: string): string[] =>
  family
    .split(',')
    .map((n) => n.trim().replace(/^["']|["']$/g, '').toLowerCase())
    .filter(Boolean);

/** The family names the book declares itself with `@font-face`, lower-cased. */
function ownFaces(doc: Document): Set<string> {
  const out = new Set<string>();
  for (const sheet of Array.from(doc.styleSheets)) {
    let rules: CSSRule[];
    try {
      rules = Array.from(sheet.cssRules);
    } catch {
      continue;
    }
    for (const rule of rules) {
      if (!rule.cssText.trimStart().startsWith('@font-face')) continue;
      const family = names((rule as CSSStyleRule).style?.getPropertyValue('font-family') ?? /font-family:\s*([^;}]*)/.exec(rule.cssText)?.[1] ?? '');
      for (const n of family) if (!OURS.has(n)) out.add(n);
    }
  }
  return out;
}

function available(doc: Document, name: string): boolean {
  try {
    return doc.fonts?.check ? doc.fonts.check(`16px "${name}"`) : true;
  } catch {
    return true;
  }
}

/**
 * With the publisher's font and styles on, a text element whose named families are all missing (not installed, not
 * embedded by the book) gets Lora; so does one naming only generic families. Safe to call again after each layout change.
 */
export function applyFallbackFont(doc: Document, layout: FrameLayout): void {
  doc.querySelectorAll(`style[${MARK}]`).forEach((el) => el.remove());
  doc.querySelectorAll(`[${MARK}]`).forEach((el) => el.removeAttribute(MARK));
  const win = doc.defaultView;
  if (layout.font !== 'publisher' || !layout.publisherStyles || !doc.body || !win) return;
  const faces = ownFaces(doc);
  const missing = new Map<string, boolean>();
  const isMissing = (n: string): boolean => {
    if (OURS.has(n) || faces.has(n)) return false;
    let m = missing.get(n);
    if (m === undefined) missing.set(n, (m = !available(doc, n)));
    return m;
  };
  let any = false;
  const root = doc.body;
  for (const el of [root, ...Array.from(root.querySelectorAll('*'))]) {
    if (!el.textContent || NOT_TEXT.has(el.localName)) continue;
    const family = names(win.getComputedStyle(el).fontFamily);
    if (family.length === 0) continue;
    // Generic families name no font: only the named ones decide. With none, the book's own faces decide.
    const named = family.filter((n) => !GENERIC.has(n));
    if (named.length === 0 ? faces.size > 0 : !named.every(isMissing)) continue;
    // A monospace stack is code, whatever the tag.
    if (family.includes('monospace') || family.includes('ui-monospace')) continue;
    el.setAttribute(MARK, '');
    any = true;
  }
  if (!any) return;
  const style = doc.createElement('style');
  style.setAttribute(MARK, '');
  style.textContent = `[${MARK}] { font-family: ${FONT_STACKS.lora} !important; }`;
  (doc.head ?? doc.documentElement).append(style);
}
