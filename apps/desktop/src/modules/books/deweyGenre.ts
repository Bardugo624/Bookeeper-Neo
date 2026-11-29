/**
 * The translation key of the genre a Dewey class suggests, from the most precise rule to the
 * hundreds; `null` when the class is not a number.
 */
export function deweyGenre(dewey: string | null | undefined): string | null {
  const digits = /^\s*(\d{3})/.exec(dewey ?? '')?.[1];
  if (!digits) return null;
  const [a, b, c] = digits;
  let name: string;
  if (a === '8' && c === '3') name = 'narrativa';
  else if (a === '8' && c === '1') name = 'poesia';
  else if (a === '8' && c === '2') name = 'teatro';
  else if (digits === '741') name = 'fumetti';
  else if (a === '9' && b === '2') name = 'biografie';
  else name = `c${a}`;
  return `books.lookup.dewey.${name}`;
}
