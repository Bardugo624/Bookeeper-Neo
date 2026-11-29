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
  onPick(field: ChoiceField, value: string | string[]): void;
}

/** "Other versions (2)": the values the other sources gave for a field, in a menu. Nothing without any. */
export function FieldChoices({ field, metadata, onPick }: FieldChoicesProps) {
  const t = useT();
  const name = FIELDS[field];
  const others = metadata?.alternatives?.filter((a) => a.field === name) ?? [];
  if (!metadata || others.length === 0) return null;
  const current = inUse(metadata, field);
  const used = metadata.field_sources?.[name];
  const entries = [
    ...(current !== null ? [{ value: current, source: used ?? metadata.sources[0] ?? '' }] : []),
    ...others,
  ];
  return (
    <div className={styles.choices}>
      <Menu
        align="start"
        trigger={
          <Button type="button" variant="ghost" size="sm">
            {t('books.lookup.choices.other', { count: others.length })}
          </Button>
        }
        items={entries.map((e, i) => ({
          id: `${i}`,
          icon: i === 0 && current !== null ? ('check' as const) : ('blank' as const),
          label: e.value,
          secondary: e.source ? `· ${sourceName(t, e.source)}` : undefined,
          onSelect: () => onPick(field, choiceValue(field, e.value)),
        }))}
      />
    </div>
  );
}
