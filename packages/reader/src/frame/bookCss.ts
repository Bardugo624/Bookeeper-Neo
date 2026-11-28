import type { FontChoice, FrameLayout } from '../engine/protocol';

/** The font stacks. `lora` and `inter` come from `@bookeeper/ui/fonts.css`, which the frame page loads. */
export const FONT_STACKS: Record<Exclude<FontChoice, 'publisher'>, string> = {
  lora: "'Lora Variable', Georgia, serif",
  inter: "'Inter Variable', system-ui, sans-serif",
  serif: 'ui-serif, Georgia, serif',
  sans: 'system-ui, sans-serif',
};

/** Goes before the book's own rules: the font a book without one falls back to, which its own rules override. */
export function bookFontBefore(layout: FrameLayout): string {
  return layout.font === 'publisher' && layout.publisherStyles ? `body { font-family: ${FONT_STACKS.lora}; }` : '';
}

/** Whether a `#rrggbb` page color is dark (the Dark and Black themes). */
function isDark(hex: string): boolean {
  const m = /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(hex.trim());
  if (!m) return false;
  const h = m[1]!.length === 3 ? m[1]!.replace(/./g, '$&$&') : m[1]!;
  const [r, g, b] = [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16));
  return (0.2126 * r! + 0.7152 * g! + 0.0722 * b!) / 255 < 0.5;
}

/**
 * The reader's style sheet for the book's pages. With the publisher's styles on, the book keeps its own
 * rules and ours only fill the gaps; with them off, ours win. Colors always win: a dark theme must never
 * show a publisher's dark ink on it. `::selection` is the system's.
 */
export function bookCss(layout: FrameLayout): string {
  const { colors, font, fontSize, lineHeight, justify, hyphenate, publisherStyles } = layout;
  const own = !publisherStyles;
  // The book's own font stays only when asked for and allowed; when it has none, Lora.
  const family = font === 'publisher' ? FONT_STACKS.lora : FONT_STACKS[font];
  const keepBookFont = font === 'publisher' && publisherStyles;
  const chosen = font !== 'publisher';
  const hyphens = hyphenate ? 'auto' : 'manual';
  const align = justify ? 'justify' : 'start';

  const rules = [
    `html {
  color: ${colors.ink} !important;
  background: ${colors.page} !important;
  font-size: ${fontSize}px !important;
  ${keepBookFont ? `font-family: ${FONT_STACKS.lora};` : ''}
  -webkit-text-size-adjust: none;
  text-size-adjust: none;
  hyphens: ${hyphens};
  -webkit-hyphens: ${hyphens};
}`,
    `body {
  color: ${colors.ink} !important;
  background: transparent !important;
  line-height: ${lineHeight};
  ${keepBookFont ? '' : `font-family: ${family}${chosen ? ' !important' : ''};`}
  ${justify || own ? `text-align: ${align};` : ''}
}`,
    `a:any-link { color: ${colors.link}; }`,
    `img, svg, video { max-width: 100%; object-fit: contain; }`,
  ];
  if (justify && publisherStyles) rules.push(`p { text-align: ${align}; }`);
  if (!own) {
    // The book keeps its rules, but never its colors: a dark theme must not show dark ink.
    rules.push(`body *:not(a:any-link):not(img):not(svg):not(video) {
  color: inherit !important;
  background-color: transparent !important;
}
/* A specific book rule with !important must not win over the theme's link color. */
html body a:any-link:any-link:any-link { color: ${colors.link} !important; }`);
  } else {
    rules.push(`body *:not(a:any-link) {
  color: inherit !important;
  background: transparent !important;
}
body *:not(img):not(svg):not(video) {
  ${keepBookFont || chosen ? '' : `font-family: inherit !important;`}
  line-height: inherit !important;
  text-align: ${align} !important;
  hyphens: ${hyphens} !important;
}
a:any-link { color: ${colors.link} !important; }`);
  }
  if (chosen) {
    // The chosen family reaches every element but images and fixed-width text, whatever the book names. In a layer,
    // its !important beats the book's own !important rules, which are unlayered.
    rules.push(`@layer reader-font {
  body { font-family: ${family} !important; }
  body *:not(img):not(svg):not(video):not(code):not(pre):not(kbd):not(samp):not(tt) {
    font-family: inherit !important;
  }
}`);
  }
  if (isDark(colors.page)) rules.push('img { filter: brightness(0.85); }');
  return rules.join('\n');
}
