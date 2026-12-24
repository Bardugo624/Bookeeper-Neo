import { useState } from 'react';
import type { Metadata } from '@bookeeper/api';
import { Button } from '@bookeeper/ui/base';
import { Menu } from '@bookeeper/ui/overlays';
import { useT } from '../../app';
import { sourceName } from './LookupNotice';
import type { BookFormValues } from './bookFormModel';
import styles from './BookForm.module.css';

/** The fields of a lookup that can have other versions: the core's name and the form's. */
const FIELDS = {
  title: 'title',
  authors: 'authors',
  publisher: 'publisher',
  year: 'published_year',
  pages: 'page_count',
} as const satisfies Partial<Record<keyof BookFormValues, string>>;

export type ChoiceField = keyof typeof FIELDS;

/** What a version of a field writes into the form. */
export function choiceValue(field: ChoiceField, value: string): string | string[] {
  return field === 'authors' ? value.split(';').map((a) => a.trim()).filter(Boolean) : value;
}

function inUse(metadata: Metadata, field: ChoiceField): string | null {
  const v = (metadata as unknown as Record<string, unknown>)[FIELDS[field]];
  if (Array.isArray(v)) return v.length > 0 ? v.join('; ') : null;
  return v === null || v === undefined || v === '' ? null : String(v);
}

export interface FieldChoicesProps {
  field: ChoiceField;
  /** The lookup; absent when there was none (or the book is being edited). */
  metadata: Metadata | null | undefined;
  /** What the form holds now; the check goes to the version equal to it. Absent: the lookup's own value. */
  value?: string | string[] | number | null;
  onPick(field: ChoiceField, value: string | string[]): void;
}

/** "Other versions (2)": the values the other sources gave for a field, in a menu. Nothing without any. */
export function FieldChoices({ field, metadata, value, onPick }: FieldChoicesProps) {
  const t = useT();
  // The dialog body, so the menu flips upward instead of covering the footer buttons.
  const [boundary, setBoundary] = useState<Element | null>(null);
  const name = FIELDS[field];
  const others = metadata?.alternatives?.filter((a) => a.field === name) ?? [];
  if (!metadata || others.length === 0) return null;
  const current = inUse(metadata, field);
  const used = metadata.field_sources?.[name];
  const entries = [
    ...(current !== null ? [{ value: current, source: used ?? metadata.sources[0] ?? '' }] : []),
    ...others,
  ];
  // Authors compare as a list: empty entries (a fresh «Aggiungi autore») and padding do not count.
  const norm = (v: string): string => JSON.stringify(field === 'authors' ? choiceValue(field, v) : [v.trim()]);
  const now =
    value === undefined
      ? undefined
      : Array.isArray(value)
        ? JSON.stringify(value.map((a) => a.trim()).filter(Boolean))
        : norm(String(value ?? ''));
  const checked = (e: { value: string }, i: number): boolean =>
    now === undefined ? i === 0 && current !== null : norm(e.value) === now;
  return (
    <div className={styles.choices} ref={(el) => setBoundary(el?.closest('[data-dialog-content]')?.parentElement ?? null)}>
      <Menu
        collisionBoundary={boundary ?? undefined}
        align="start"
        trigger={
          <Button type="button" variant="ghost" size="sm">
            {t('books.lookup.choices.other', { count: others.length })}
          </Button>
        }
        items={entries.map((e, i) => ({
          id: `${i}`,
          icon: checked(e, i) ? ('check' as const) : ('blank' as const),
          label: e.value,
          secondary: e.source ? t('books.lookup.choices.item', { value: '', source: sourceName(t, e.source) }).trim() : undefined,
          onSelect: () => onPick(field, choiceValue(field, e.value)),
        }))}
      />
    </div>
  );
}
