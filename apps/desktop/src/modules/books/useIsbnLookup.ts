import { useEffect, useRef, useState } from 'react';
import { useMutation, useQuery } from '@tanstack/react-query';
import type { BookOut, Metadata } from '@bookeeper/api';
import { ApiError } from '@bookeeper/api';
import { useClient, useSession } from '../../session';
import { isbnForms } from './isbn';

/** How each visible source fared, in the core's order. */
export type LookupProviders = Awaited<ReturnType<ReturnType<typeof useClient>['lookupIsbnReport']>>['providers'];

export type LookupOutcome = (
  | { kind: 'found'; metadata: Metadata; existing: BookOut | null; providers: LookupProviders; complete: boolean }
  | { kind: 'notFound'; existing: BookOut | null; providers: LookupProviders; complete: boolean }
  | { kind: 'failed'; error: unknown }
) & {
  /** Asks the sources again, past the core's memory; set by the editor that shows the outcome. */
  retry?: () => void;
  retrying?: boolean;
};

export interface LookupRequest {
  isbn: string;
  /** Skip the core's memory of earlier answers. */
  fresh?: boolean;
}

/**
 * The book already in the library under this ISBN, in either of its forms (an ISBN-10 and its
 * ISBN-13 are the same book). The core has no "duplicate ISBN" error, so the library is searched.
 */
export async function findExistingByIsbn(client: ReturnType<typeof useClient>, isbn: string | string[]): Promise<BookOut | null> {
  const forms = [...new Set((Array.isArray(isbn) ? isbn : [isbn]).flatMap((i) => isbnForms(i)))];
  if (forms.length === 0) return null;
  const found = await Promise.all(
    forms.map((q) => client.listBooks({ q, limit: 20 }).then((r) => r.items, () => [] as BookOut[])),
  );
  return found.flat().find((b) => forms.includes(b.isbn_13 ?? '') || forms.includes(b.isbn_10 ?? '')) ?? null;
}

/** The ISBN a hand-typed form holds, once typing paused: the duplicate, when the library has one. */
export function useTypedIsbnDuplicate(isbn13: string, isbn10: string, enabled: boolean): BookOut | null {
  const client = useClient();
  const connectionId = useSession((s) => s.connection?.id);
  const typed = `${isbn13}|${isbn10}`;
  const [settled, setSettled] = useState(typed);
  useEffect(() => {
    const id = setTimeout(() => setSettled(typed), TYPING_PAUSE_MS);
    return () => clearTimeout(id);
  }, [typed]);
  const [a = '', b = ''] = settled.split('|');
  const forms = [...new Set([...isbnForms(a), ...isbnForms(b)])];
  const query = useQuery({
    queryKey: ['books', connectionId, 'isbn-duplicate', forms],
    enabled: enabled && forms.length > 0,
    retry: false,
    gcTime: 0,
    queryFn: () => findExistingByIsbn(client, forms),
  });
  return enabled && forms.length > 0 ? (query.data ?? null) : null;
}

/** Quiet time after the last keystroke before a typed ISBN is searched. */
export const TYPING_PAUSE_MS = 500;

/** Pause between two asks while some source is still working. */
export const POLL_MS = 400;

/** Failures in a row after which the search gives up. */
export const MAX_FAILURES = 10;

/** Wait before asking again after `failures` failed asks in a row: 400, 800, 1600 ms, then 3 s. */
export function failureDelay(failures: number): number {
  return failures <= 3 ? POLL_MS * 2 ** (failures - 1) : 3000;
}

/** One report of the sources; `complete` missing (an older server) counts as true. */
export async function askReport(
  client: ReturnType<typeof useClient>,
  isbn: string,
  existing: BookOut | null,
  fresh = false,
): Promise<LookupOutcome> {
  try {
    const report = await client.lookupIsbnReport(isbn, fresh ? { fresh: true, partial: true } : { partial: true });
    const complete = (report as { complete?: boolean }).complete !== false;
    if (!report.metadata) return { kind: 'notFound', existing, providers: report.providers, complete };
    return { kind: 'found', metadata: report.metadata, existing, providers: report.providers, complete };
  } catch (error) {
    if (error instanceof ApiError && error.code === 'isbn_not_found') return { kind: 'notFound', existing, providers: [], complete: true };
    return { kind: 'failed', error };
  }
}

/**
 * ISBN lookup through the core, which merges its sources, names the ones that answered in
 * `sources` and reports how each visible source fared in `providers`. The search asks again while
 * sources are pending, until a first book appears or the search is over; the editor goes on
 * asking after that. The core has no "duplicate ISBN" error, so the library is searched for the
 * same ISBN too, to point at the copy that is already there.
 */
export function useIsbnLookup() {
  const client = useClient();
  const alive = useRef(true);
  useEffect(() => {
    alive.current = true;
    return () => {
      alive.current = false;
    };
  }, []);
  return useMutation({
    mutationFn: async ({ isbn, fresh }: LookupRequest): Promise<LookupOutcome> => {
      const existing = await findExistingByIsbn(client, isbn);
      let outcome = await askReport(client, isbn, existing, fresh);
      let failures = 0;
      while (alive.current && ((outcome.kind === 'notFound' && !outcome.complete) || (outcome.kind === 'failed' && failures > 0 && failures < MAX_FAILURES))) {
        const wait = outcome.kind === 'failed' ? failureDelay(failures) : POLL_MS;
        await new Promise((r) => setTimeout(r, wait));
        if (!alive.current) break;
        const next = await askReport(client, isbn, existing);
        failures = next.kind === 'failed' ? failures + 1 : 0;
        outcome = next;
      }
      return outcome;
    },
  });
}

/** The number the core proposes for the next book; fetched when the form opens. */
export function useNextProgressive(enabled: boolean) {
  const client = useClient();
  const connectionId = useSession((s) => s.connection?.id);
  return useQuery({
    queryKey: ['books', connectionId, 'next-progressive'],
    enabled,
    retry: false,
    gcTime: 0,
    queryFn: () => client.nextProgressive(),
  });
}
