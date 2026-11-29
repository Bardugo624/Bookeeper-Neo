import type { FormEvent } from 'react';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { ApiError, type BookOut } from '@bookeeper/api';
import { useT } from '../../app';
import { useClient } from '../../session';
import { useFormState } from '../../kit';
import {
  applyMetadata, emptyForm, fromBook, toCreateBody, toPatchBody, validateBook, type BookFormValues,
} from './bookFormModel';
import { MAX_FAILURES, POLL_MS, failureDelay, useIsbnLookup, useNextProgressive, useTypedIsbnDuplicate, type LookupOutcome } from './useIsbnLookup';
import { sameSet } from '../tags';
import { useBookWrites, type CoverPlan, type SaveResult } from './useBookWrites';

export interface UseBookEditor {
  form: ReturnType<typeof useFormState<BookFormValues>>;
  outcome: LookupOutcome | null;
  candidates: string[];
  plan: CoverPlan;
  setPlan(plan: CoverPlan): void;
  /** Placeholder color: the stored one until the user picks; null is "Automatic". */
  color: string | null;
  setColor(color: string | null): void;
  /** A book already in the library under the ISBN typed by hand, after the typing paused. */
  duplicate: BookOut | null;
  /** Ids of the tags chosen for the book. */
  tagIds: string[];
  setTagIds(ids: string[]): void;
  saving: boolean;
  /** Fills the form from a lookup (or leaves it empty with the ISBN typed in). */
  start(result: { isbn: string; outcome: LookupOutcome | null }): void;
  /** Empties everything for the next book, in place. */
  reset(): void;
  /** A form `onSubmit`; `another` keeps the panel open afterwards. */
  save(another: boolean): (event?: FormEvent) => Promise<void>;
}

/** State and writes of the "New book" / "Edit book" form. `onSaved` runs after a successful write. */
export function useBookEditor(
  book: BookOut | undefined,
  onSaved: (result: SaveResult | null, another: boolean) => void,
  /** A cover is stored for `book`: only then can "Remove" delete anything. */
  hadCover = false,
): UseBookEditor {
  const t = useT();
  const client = useClient();
  const writes = useBookWrites();
  const initial = useMemo(() => (book ? fromBook(book) : emptyForm()), [book]);
  const validate = useCallback((v: BookFormValues) => validateBook(v, t), [t]);
  const form = useFormState(initial, validate);
  const [outcome, setOutcome] = useState<LookupOutcome | null>(null);
  const lookup = useIsbnLookup();
  const searched = useRef('');
  // Bumped by every new lookup and by `reset()`: a retry that answers later belongs to an older
  // book and is ignored.
  const generation = useRef(0);
  // The form as it is now, not as it was when "Retry" was clicked.
  const latest = useRef(form.values);
  latest.current = form.values;
  // Fields the person changed by hand (even if emptied again). Writes of this hook are told apart
  // through `own`: key -> value written, expected on the next render.
  const edited = useRef(new Set<keyof BookFormValues>());
  const own = useRef(new Map<keyof BookFormValues, unknown>());
  const prevValues = useRef(form.values);
  const resync = useRef(false);
  if (prevValues.current !== form.values) {
    const before = prevValues.current;
    prevValues.current = form.values;
    if (resync.current) {
      resync.current = false;
      own.current.clear();
    } else {
      for (const key of Object.keys(form.values) as Array<keyof BookFormValues>) {
        if (form.values[key] === before[key]) continue;
        if (own.current.has(key) && JSON.stringify(own.current.get(key)) === JSON.stringify(form.values[key])) {
          own.current.delete(key);
        } else {
          edited.current.add(key);
        }
      }
    }
  }
  // Fields this hook wrote itself: one the person emptied afterwards is theirs, not to refill.
  const autofilled = useRef(new Set<keyof BookFormValues>());
  // Bumped when a different search starts, to restart the polling below.
  const [epoch, setEpoch] = useState(0);
  const [plan, setPlan] = useState<CoverPlan>({ kind: 'keep' });
  // `undefined` until the user picks a color: what is stored then stays as it is.
  const [picked, setColor] = useState<string | null | undefined>(undefined);
  const color = picked === undefined ? (book?.cover_color ?? null) : picked;
  // An ISBN typed by hand is checked against the library; one from the lookup already was.
  const duplicate = useTypedIsbnDuplicate(form.values.isbn13, form.values.isbn10, !book && outcome === null);
  const [tagIds, setTagIds] = useState<string[]>(() => book?.tags.map((tag) => tag.id) ?? []);
  const proposal = useNextProgressive(!book);
  const proposed = useRef(false);

  // The core proposes the next number; it never overwrites what the user already typed.
  const { setValue } = form;
  const typed = form.values.progressive;
  const next = proposal.data?.next;
  useEffect(() => {
    if (next === undefined || proposed.current) return;
    proposed.current = true;
    if (typed === '') {
      own.current.set('progressive', String(next));
      setValue('progressive', String(next));
    }
  }, [next, typed, setValue]);

  const start: UseBookEditor['start'] = ({ isbn, outcome: result }) => {
    searched.current = isbn;
    generation.current += 1;
    autofilled.current.clear();
    edited.current.clear();
    setEpoch((n) => n + 1);
    setOutcome(result);
    const base = { ...form.values, isbn13: isbn.length === 13 ? isbn : '', isbn10: isbn.length === 10 ? isbn : '' };
    const filled = result?.kind === 'found' ? applyMetadata(base, result.metadata) : base;
    for (const key of Object.keys(filled) as Array<keyof BookFormValues>) {
      if (filled[key] !== form.values[key]) {
        own.current.set(key, filled[key]);
        setValue(key, filled[key]);
        if (result?.kind === 'found') autofilled.current.add(key);
      }
    }
  };

  /** Fills the fields that are empty and that the person has not touched. */
  const fillEmpty = (metadata: Parameters<typeof applyMetadata>[1]) => {
    const now = latest.current;
    const filled = applyMetadata(now, metadata);
    for (const key of Object.keys(filled) as Array<keyof BookFormValues>) {
      const v = now[key] as unknown;
      const empty = Array.isArray(v) ? v.every((x) => String(x).trim() === '') : v === '';
      if (!empty || filled[key] === now[key]) continue;
      if (edited.current.has(key) || autofilled.current.has(key)) continue;
      autofilled.current.add(key);
      own.current.set(key, filled[key]);
      setValue(key, filled[key]);
    }
  };

  // While some source is pending, the report is asked again; later arrivals fill what is still
  // empty. Closing the dialog (unmount), a new ISBN or "reset" ends it.
  const incomplete = outcome?.kind === 'found' && !outcome.complete;
  useEffect(() => {
    if (!incomplete) return;
    const isbn = searched.current;
    const asked = generation.current;
    let stop = false;
    void (async () => {
      let failures = 0;
      for (;;) {
        await new Promise((r) => setTimeout(r, failures > 0 ? failureDelay(failures) : POLL_MS));
        if (stop) return;
        // The ISBN edited in the form itself: this search is no longer the person's book.
        if (edited.current.has('isbn13') || edited.current.has('isbn10')) return;
        let report;
        try {
          report = await client.lookupIsbnReport(isbn, { partial: true });
        } catch (error) {
          // A failed request is not the end: ask again, a little later each time, up to a limit.
          failures += 1;
          if (stop || asked !== generation.current) return;
          if (failures >= MAX_FAILURES) {
            setOutcome({ kind: 'failed', error });
            return;
          }
          continue;
        }
        failures = 0;
        if (stop || asked !== generation.current) return;
        const complete = (report as { complete?: boolean }).complete !== false;
        setOutcome((prev) => (prev?.kind === 'found'
          ? { ...prev, metadata: report.metadata ?? prev.metadata, providers: report.providers, complete }
          : prev));
        if (report.metadata) fillEmpty(report.metadata);
        if (complete) return;
      }
    })();
    return () => {
      stop = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [incomplete, epoch, client]);

  // The ISBN edited in the form while sources are still pending: the old search's box goes away.
  const isbnEdited = edited.current.has('isbn13') || edited.current.has('isbn10');
  useEffect(() => {
    if (isbnEdited && incomplete) setOutcome(null);
  }, [isbnEdited, incomplete]);

  // "Retry" asks the sources again. The form is filled only if the first answer had nothing, so
  // what the user already edited stays.
  const retry = () => {
    const isbn = searched.current;
    if (!isbn || lookup.isPending) return;
    const had = outcome?.kind === 'found';
    const asked = generation.current;
    lookup.mutate({ isbn, fresh: true }, {
      onSuccess: (result) => {
        if (asked !== generation.current || isbn !== searched.current) return;
        // A worse answer never replaces a better one: a failed retry leaves what was shown.
        if (result.kind === 'failed') return;
        setEpoch((n) => n + 1);
        if (had) {
          if (result.kind === 'found') setOutcome(result);
          return;
        }
        setOutcome(result);
        // Only the empty fields are filled; what the user typed meanwhile stays.
        if (result.kind === 'found') fillEmpty(result.metadata);
      },
    });
  };

  const { reset: resetForm } = form;
  const { reset: resetLookup } = lookup;
  const reset = () => {
    generation.current += 1;
    autofilled.current.clear();
    edited.current.clear();
    own.current.clear();
    resync.current = true;
    searched.current = '';
    resetLookup();
    resetForm();
    setOutcome(null);
    setPlan({ kind: 'keep' });
    setColor(undefined);
    setTagIds([]);
    proposed.current = false;
  };

  const save = (another: boolean) =>
    form.submit(async (values) => {
      try {
        if (book) {
          const patch = toPatchBody(book, values);
          if (picked !== undefined && picked !== (book.cover_color ?? null)) patch.cover_color = picked;
          const removesNothing = plan.kind === 'remove' && !hadCover;
          const tagsChanged = !sameSet(tagIds, book.tags.map((tag) => tag.id));
          // Nothing changed: nothing is sent.
          if (Object.keys(patch).length === 0 && !tagsChanged && (plan.kind === 'keep' || removesNothing)) return onSaved(null, false);
          const saved = await writes.update.mutateAsync({
            id: book.id, patch, cover: plan, hadCover, tagIds: tagsChanged ? tagIds : undefined,
          });
          onSaved(saved, false);
        } else {
          onSaved(await writes.create.mutateAsync({ body: { ...toCreateBody(values), ...(color ? { cover_color: color } : {}) }, cover: plan, tagIds }), another);
        }
      } catch (e) {
        if (!(e instanceof ApiError && e.code === 'progressive_taken')) throw e;
        form.setErrors({ progressive: t('books.form.errors.progressiveTaken') });
        document.querySelector<HTMLElement>('[name="progressive"]')?.focus();
      }
    });

  return {
    form,
    outcome: outcome ? { ...outcome, retry, retrying: lookup.isPending } : outcome,
    candidates: outcome?.kind === 'found' ? outcome.metadata.cover_candidates : [],
    plan,
    setPlan,
    color,
    setColor,
    duplicate,
    tagIds,
    setTagIds,
    saving: form.submitting,
    start,
    reset,
    save,
  };
}
