import { useQuery } from '@tanstack/react-query';
import { ApiError, type LabelBook, type LabelEntriesRequest, type LabelEntry, type LabelRow, type LabelShelf, type SheetItem } from '@bookeeper/api';
import { usePermission } from '../../kit';
import { useClient, useSession } from '../../session';

const COUNT_REFRESH_MS = 5 * 60 * 1000;

/** Root of every query of this module: writes invalidate it as a whole. */
export function useLabelsKey(): readonly ['labels', string | undefined] {
  const connectionId = useSession((s) => s.connection?.id);
  return ['labels', connectionId];
}

/**
 * Labels waiting to be printed, for the sidebar badge (`null` until known, or when the server is too old to
 * know them). It refreshes every five minutes, on focus and after any write (they invalidate the root key).
 */
export function useLabelsCount(): number | null {
  const client = useClient();
  const key = useLabelsKey();
  const { data } = useQuery({
    queryKey: [...key, 'count'],
    retry: false,
    refetchInterval: COUNT_REFRESH_MS,
    refetchOnWindowFocus: true,
    queryFn: () => client.labelsCount(),
  });
  return data?.total ?? null;
}

/** Only who can edit the library prints labels. */
export function useCanWriteLabels(): boolean {
  return usePermission().can('write');
}

export interface LabelsData {
  books: LabelBook[];
  rows: LabelRow[];
  /** Unix seconds of the last print; `null` when nothing was ever printed. */
  lastPrintedAt: number | null;
  /** A chosen set (books, a batch, a cabinet): its entries in the server's order, books, shelves and cabinets together. */
  entries?: Entry[];
  /** How many chosen labels no longer exist (a batch whose books or shelves are gone). */
  missing?: number;
  /** The cabinet's name, when the choice was a cabinet. */
  shelfName?: string | null;
}

/** True when the server answered 404: it does not know the new labels yet. */
export function isOldServer(error: unknown): boolean {
  return error instanceof ApiError && error.status === 404;
}

/**
 * The queue, or (with `choice`) the labels chosen some other way: books from the library, a past batch, later a cabinet.
 * One hook for every choice: the server answers `POST /labels/entries` already in order. The two never run together:
 * `choice === null` is the queue.
 */
export function useLabelsData(choice: LabelEntriesRequest | null) {
  const client = useClient();
  const key = useLabelsKey();
  const picked = choice !== null;
  const queue = useQuery({
    queryKey: [...key, 'queue'],
    enabled: !picked,
    retry: false,
    // As the batches do: an answer given on another computer changes both.
    refetchOnWindowFocus: true,
    queryFn: () => client.labelsQueue(),
  });
  const chosen = useQuery({
    queryKey: [...key, 'entries', choice],
    enabled: picked,
    retry: false,
    queryFn: () => client.labelEntries(choice ?? {}),
  });
  const active = picked ? chosen : queue;
  let data: LabelsData | undefined;
  if (picked && chosen.data) {
    const entries = chosen.data.entries.map(entryOf);
    data = {
      books: entries.flatMap((e) => (e.kind === 'book' ? [e.book] : [])),
      rows: entries.flatMap((e) => (e.kind === 'row' ? [e.row] : [])),
      lastPrintedAt: null,
      entries,
      missing: chosen.data.missing,
      shelfName: chosen.data.shelf_name ?? null,
    };
  } else if (!picked && queue.data) {
    data = { books: queue.data.books, rows: queue.data.rows, lastPrintedAt: queue.data.last_printed_at ?? null };
  }
  return { data, isPending: active.isPending, error: active.error, refetch: () => void active.refetch() };
}

/** Rows of the page need a stable key; a book and a shelf row never collide. */
export type Entry =
  | { key: string; kind: 'book'; book: LabelBook }
  | { key: string; kind: 'row'; row: LabelRow }
  | { key: string; kind: 'shelf'; shelf: LabelShelf };
export type GroupId = 'new' | 'moved' | 'unplaced' | 'rows' | 'books';
export interface Group {
  id: GroupId;
  entries: Entry[];
}

export const bookEntry = (book: LabelBook): Entry => ({ key: `b:${book.book_id}`, kind: 'book', book });
export const rowEntry = (row: LabelRow): Entry => ({ key: `r:${row.shelf_id}:${row.row}`, kind: 'row', row });
export const shelfEntry = (shelf: LabelShelf): Entry => ({ key: `s:${shelf.shelf_id}`, kind: 'shelf', shelf });

/** An entry as the server sends it. */
export function entryOf(e: LabelEntry): Entry {
  if (e.kind === 'book') return bookEntry(e.book);
  return e.kind === 'row' ? rowEntry(e.row) : shelfEntry(e.shelf);
}

/** Never printed and not on a shelf yet: the label could not say where the book goes. */
export const isUnplaced = (b: LabelBook): boolean => b.reason !== 'moved' && !b.location;

/** The cabinets that have something in the queue, in cabinet-code order. */
export interface Unit {
  shelfId: string;
  name: string;
  room: string | null;
  labelCode: number;
  books: number;
  rows: number;
}

export function unitsOf(data: LabelsData): Unit[] {
  const units = new Map<string, Unit>();
  const touch = (shelfId: string, name: string, room: string | null | undefined, labelCode: number) => {
    let u = units.get(shelfId);
    if (!u) {
      u = { shelfId, name, room: room ?? null, labelCode, books: 0, rows: 0 };
      units.set(shelfId, u);
    }
    return u;
  };
  for (const b of data.books) if (b.location) touch(b.location.shelf_id, b.location.shelf_name, b.location.room_name, b.location.label_code).books++;
  for (const r of data.rows) touch(r.shelf_id, r.shelf_name, r.room_name, r.label_code).rows++;
  return [...units.values()].sort((a, b) => a.labelCode - b.labelCode);
}

/** Position of an entry inside one cabinet: the label of a shelf comes before its books. */
function inCabinet(e: Entry): [number, number, number] {
  if (e.kind === 'shelf') return [0, 0, 0];
  if (e.kind === 'row') return [e.row.row, 0, 0];
  const loc = e.book.location;
  return [loc?.row ?? 0, 1, loc?.slot ?? 0];
}

/**
 * The page's groups. The queue has up to four (new books, moved books, books without a place, new shelves); filtered by a
 * cabinet, the shelves fold into the first group, each before its own books. Picked books are one group.
 */
export function buildGroups(data: LabelsData, picked: boolean, unit: string | null): Group[] {
  if (picked) {
    const entries = data.entries ?? data.books.map(bookEntry);
    return entries.length ? [{ id: 'books', entries }] : [];
  }
  const inUnit = <T extends { shelf_id: string }>(x: T) => unit === null || x.shelf_id === unit;
  const books = data.books.filter((b) => unit === null || (b.location !== null && b.location !== undefined && inUnit(b.location)));
  const fresh = books.filter((b) => b.reason !== 'moved' && !isUnplaced(b)).map(bookEntry);
  const unplaced = books.filter(isUnplaced).map(bookEntry);
  const moved = books.filter((b) => b.reason === 'moved').map(bookEntry);
  let rows = data.rows.filter(inUnit).map(rowEntry);
  let first = fresh;
  if (unit !== null) {
    first = [...rows, ...fresh].sort((a, b) => {
      const [x, y] = [inCabinet(a), inCabinet(b)];
      return x[0] - y[0] || x[1] - y[1] || x[2] - y[2];
    });
    rows = [];
  }
  const groups: Group[] = [
    { id: 'new', entries: first },
    { id: 'moved', entries: moved },
    { id: 'unplaced', entries: unplaced },
    { id: 'rows', entries: rows },
  ];
  return groups.filter((g) => g.entries.length > 0);
}

/** Keys that start unticked: the books without a place (never in the picked mode). */
export function unplacedKeys(data: LabelsData, picked: boolean): Set<string> {
  return new Set(picked ? [] : data.books.filter(isUnplaced).map((b) => bookEntry(b).key));
}

/** What the sheet bar prints: the ticked entries, in the order the page shows them. */
export function selectedItems(groups: Group[], off: ReadonlySet<string>): SheetItem[] {
  const items: SheetItem[] = [];
  for (const g of groups) {
    for (const e of g.entries) {
      if (off.has(e.key)) continue;
      if (e.kind === 'book') items.push({ book: e.book.book_id });
      else if (e.kind === 'row') items.push({ row: { label_code: e.row.label_code, row: e.row.row } });
      else items.push({ shelf: { label_code: e.shelf.label_code } });
    }
  }
  return items;
}
