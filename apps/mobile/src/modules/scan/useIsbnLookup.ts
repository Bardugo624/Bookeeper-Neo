import { useEffect, useState, useSyncExternalStore } from 'react';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { ApiError, type BookOut, type Metadata } from '@bookeeper/api';
import { usePlatform } from '../../platform';
import { useClient, type Client } from '../../session';
import { useLibraryId } from './useLibraryId';
import type { Isbn } from './isbn';
import { libraryIndexFor, type IndexEntry } from './libraryIndex';

export type Lookup =
  | { kind: 'owned'; book: BookOut }
  /** Known from the copy kept on the phone; the server has not answered (yet). */
  | { kind: 'local'; entry: IndexEntry }
  /** Not in the copy kept on the phone, and no network to ask further. */
  | { kind: 'offline'; syncedAt: number | null }
  | { kind: 'found'; meta: Metadata; providers: Providers; complete: boolean }
  | { kind: 'none'; providers: Providers; complete: boolean };

/** Pause between two asks while some source is still answering. */
export const POLL_MS = 400;

type LookupReport = Awaited<ReturnType<Client['lookupIsbnReport']>>;

/** What each source answered, in the order the server gives. Empty when the server did not say. */
export type Providers = LookupReport['providers'];

/** The book already in the library with this ISBN, searched in both forms; the exact match wins over the fuzzy one. */
export async function findOwned(client: Client, isbn: Isbn): Promise<BookOut | null> {
  const forms = [isbn.isbn13, ...(isbn.isbn10 ? [isbn.isbn10] : [])];
  for (const q of forms) {
    const { items } = await client.listBooks({ q, limit: 10 });
    const hit = items.find((b) => b.isbn_13 === isbn.isbn13 || (isbn.isbn10 !== null && b.isbn_10 === isbn.isbn10));
    if (hit) return hit;
  }
  return null;
}

/** A bare metadata answer (no `providers`) is a report without a word on the sources. */
function asReport(r: LookupReport | Metadata): LookupReport {
  return 'providers' in r && Array.isArray(r.providers) ? r : { metadata: r as Metadata, providers: [], complete: true };
}

async function report(client: Client, isbn: Isbn, opts: { fresh?: boolean; partial?: boolean }): Promise<Lookup> {
  try {
    const r = asReport(await client.lookupIsbnReport(isbn.isbn13, opts));
    const meta = r.metadata;
    // A server that does not know `partial` sends no `complete`: that is a finished search.
    const complete = (r as { complete?: boolean }).complete !== false;
    return meta?.title?.trim()
      ? { kind: 'found', meta, providers: r.providers, complete }
      : { kind: 'none', providers: r.providers, complete };
  } catch (e) {
    if (e instanceof ApiError && e.status === 404) return { kind: 'none', providers: [], complete: true };
    throw e;
  }
}

const sleep = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));

/** Asks until there is a book to show or the search is over. */
async function resolve(client: Client, isbn: Isbn, signal: AbortSignal): Promise<Lookup> {
  const book = await findOwned(client, isbn);
  if (book) return { kind: 'owned', book };
  for (;;) {
    const r = await report(client, isbn, { partial: true });
    if (r.kind === 'none' && !r.complete && !signal.aborted) {
      await sleep(POLL_MS);
      if (!signal.aborted) continue;
    }
    return r;
  }
}

/** The phone's own copy first: it answers at once and without the network. */
function useLocalEntry(isbn: Isbn | null) {
  const libraryId = useLibraryId();
  return useQuery({
    queryKey: ['scan', libraryId, 'local', isbn?.isbn13],
    enabled: isbn !== null && libraryId !== undefined,
    retry: false,
    gcTime: 0,
    staleTime: 0,
    queryFn: async () => {
      try {
        const index = libraryIndexFor(libraryId!);
        const [entry, meta] = await Promise.all([index.get(isbn!.isbn13), index.meta()]);
        return { entry, syncedAt: meta?.syncedAt ?? null };
      } catch {
        // A broken local copy is the same as none: the server is asked as usual.
        return { entry: null, syncedAt: null };
      }
    },
  });
}

/**
 * Answers "do I have it, and if not, what is it?". Nothing of the server's answer is kept: every scan asks
 * again. A hit in the local copy shows at once and is replaced by the server's answer when it comes; with
 * no network the local copy is the whole answer.
 */
export function useIsbnLookup(isbn: Isbn | null) {
  const client = useClient();
  const { network } = usePlatform();
  const online = useSyncExternalStore(network.subscribe, network.online, () => true);
  const libraryId = useLibraryId();
  const queryClient = useQueryClient();
  const local = useLocalEntry(isbn);
  const remote = useQuery({
    queryKey: ['scan', libraryId, isbn?.isbn13],
    enabled: isbn !== null && online,
    retry: false,
    gcTime: 0,
    staleTime: 0,
    refetchOnWindowFocus: false,
    queryFn: ({ signal }) => resolve(client, isbn!, signal),
  });

  // The book is on screen already; the sources still answering are asked again until the search is over.
  const key = ['scan', libraryId, isbn?.isbn13];
  // Counts the answers: an answer equal to the last keeps the cached object, so identity cannot drive the loop.
  const [asked, setAsked] = useState(0);
  const pending = remote.data && 'complete' in remote.data && !remote.data.complete ? remote.data : null;
  useEffect(() => {
    if (!pending || !isbn) return;
    let live = true;
    const timer = setTimeout(() => {
      report(client, isbn, { partial: true })
        .then((next) => {
          if (!live) return;
          queryClient.setQueryData(key, next);
          setAsked((n) => n + 1);
        })
        .catch(() => {
          // Keep what is on screen and stop asking.
          if (live) queryClient.setQueryData(key, { ...pending, complete: true });
        });
    }, POLL_MS);
    return () => {
      live = false;
      clearTimeout(timer);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [pending, asked, isbn?.isbn13, client, queryClient]);

  const entry = local.data?.entry ?? null;
  let data: Lookup | undefined = remote.data;
  if (!data && entry) data = { kind: 'local', entry };
  else if (!data && !online && local.data) data = { kind: 'offline', syncedAt: local.data.syncedAt };
  else if (!data && !online && isbn !== null && libraryId === undefined) data = { kind: 'offline', syncedAt: null };
  const waiting = !data && ((libraryId !== undefined && local.isPending) || (online && remote.isPending));
  const error = !data && !waiting && remote.isError ? remote.error : null;
  return {
    data,
    isError: error !== null,
    error,
    refetch: () => remote.refetch(),
    /** Asks the sources again, past the server's memory. */
    retrySources: async () => {
      if (!isbn) return;
      try {
        queryClient.setQueryData(['scan', libraryId, isbn.isbn13], await report(client, isbn, { fresh: true }));
      } catch {
        // The retry failed: the answer on screen stays and the button comes back.
      }
    },
    isPending: waiting,
  };
}
