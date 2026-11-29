import { Button, Field, Input, Textarea } from '@bookeeper/ui/base';
import { Select } from '@bookeeper/ui/overlays';
import type { Metadata } from '@bookeeper/api';
import { useT } from '../../app';
import type { FormState } from '../../kit';
import { AuthorsField } from './AuthorsField';
import { OwnerField } from './OwnerField';
import { FieldChoices, type ChoiceField } from './FieldChoices';
import { deweyGenre } from './deweyGenre';
import { FORMATS, type BookFormValues } from './bookFormModel';
import styles from './BookForm.module.css';

type Form = FormState<BookFormValues>;
type TextKey = Exclude<keyof BookFormValues, 'authors'>;

/** What a lookup of the computer adds to the fields; absent for a stored book. */
export interface LookupProps {
  metadata?: Metadata | null;
}

function useTextField(form: Form, metadata?: Metadata | null) {
  const t = useT();
  const pick = (field: ChoiceField, value: string | string[]) => form.setValue(field, value as never);
  return (name: TextKey, extra: { type?: string; inputMode?: 'numeric' | 'decimal'; hint?: string; autoFocus?: boolean } = {}) => (
    <div>
      <Field label={t(`books.form.${name}`)} error={form.errors[name]} description={extra.hint}>
        <Input
          name={name}
          type={extra.type}
          autoFocus={extra.autoFocus}
          inputMode={extra.inputMode}
          value={form.values[name]}
          onChange={(e) => form.setValue(name, e.target.value)}
        />
      </Field>
      {name === 'title' || name === 'publisher' || name === 'year' || name === 'pages' ? (
        <FieldChoices field={name} metadata={metadata} value={form.values[name]} onPick={pick} />
      ) : null}
    </div>
  );
}

/** Title, subtitle, authors, publisher, year: what every book has. Takes the focus when the sheet shows. */
export function EssentialsFields({ form, metadata }: { form: Form } & LookupProps) {
  const text = useTextField(form, metadata);
  const pick = (field: ChoiceField, value: string | string[]) => form.setValue(field, value as never);
  return (
    <>
      {text('title', { autoFocus: true })}
      {text('subtitle')}
      <div>
        <AuthorsField value={form.values.authors} error={form.errors.authors} onChange={(a) => form.setValue('authors', a)} />
        <FieldChoices field="authors" metadata={metadata} value={form.values.authors} onPick={pick} />
      </div>
      <div className={styles.pair}>
        {text('publisher')}
        {text('year', { inputMode: 'numeric' })}
      </div>
    </>
  );
}

export function EditionFields({ form, metadata }: { form: Form } & LookupProps) {
  const t = useT();
  const text = useTextField(form, metadata);
  return (
    <>
      <div className={styles.pair}>
        {text('language')}
        {text('pages', { inputMode: 'numeric' })}
      </div>
      <Field label={t('books.form.format')}>
        <Select
          value={form.values.format || 'none'}
          onValueChange={(v) => form.setValue('format', v === 'none' ? '' : v)}
          options={[
            { value: 'none', label: t('books.form.formatNone') },
            ...FORMATS.map((f) => ({ value: f, label: t(`books.detail.formats.${f}`) })),
          ]}
        />
      </Field>
      <div className={styles.pair}>
        {text('isbn10')}
        {text('isbn13')}
      </div>
    </>
  );
}

export function CollectionFields({ form, metadata }: { form: Form } & LookupProps) {
  const t = useT();
  const text = useTextField(form, metadata);
  const suggestion = form.values.genre.trim() === '' ? deweyGenre(metadata?.dewey) : null;
  return (
    <>
      {text('genre')}
      {suggestion ? (
        <div className={styles.genreHint}>
          <Button type="button" variant="ghost" size="sm" onClick={() => form.setValue('genre', t(suggestion))}>
            {t('books.lookup.choices.suggestedGenre', { genre: t(suggestion) })}
          </Button>
        </div>
      ) : null}
      <div className={styles.pair}>
        <Field label={t('books.form.progressive')} error={form.errors.progressive}>
          <Input
            name="progressive"
            inputMode="numeric"
            value={form.values.progressive}
            onChange={(e) => form.setValue('progressive', e.target.value)}
          />
        </Field>
        {text('condition')}
      </div>
      <div className={styles.pair}>
        {text('acquired', { type: 'date' })}
        {text('price', { inputMode: 'decimal' })}
      </div>
      <OwnerField value={form.values.owner} onChange={(id) => form.setValue('owner', id)} />
    </>
  );
}

export function NotesFields({ form }: { form: Form } & LookupProps) {
  const t = useT();
  const area = (name: 'description' | 'notes') => (
    <Field label={t(`books.form.${name}`)} error={form.errors[name]}>
      <Textarea name={name} rows={4} value={form.values[name]} onChange={(e) => form.setValue(name, e.target.value)} />
    </Field>
  );
  return (
    <>
      {area('description')}
      {area('notes')}
    </>
  );
}
