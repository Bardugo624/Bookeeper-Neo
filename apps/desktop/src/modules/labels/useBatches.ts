import { useCallback, useEffect, useRef, useSyncExternalStore } from 'react';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { ApiError, type LabelBatch } from '@bookeeper/api';
import { useToast } from '@bookeeper/ui/overlays';
import { useT } from '../../app';
import { apiErrorMessage } from '../../kit';
import { usePlatform } from '../../platform';
import { useClient } from '../../session';
import { useLabelsDevice } from './labelsDevice';
import { isOldServer, useLabelsKey } from './useLabelsQueue';

/** «Non ancora»: the id of the batch whose question this computer put off. */
export const LATER_KEY = 'bookeeper.labels.later';

const listeners = new Set<() => void>();
/** Last value that could not be written to storage; wins over storage until a write succeeds. */
let memory: { id: string | null } | null = null;

export function readLater(): string | null {
  if (memory) return memory.id;
  try {
    return window.localStorage.getItem(LATER_KEY) || null;
  } catch {
    return null;
  }
}

/** Remembers (or, with `null`, forgets) the batch put off on this computer. */
export function writeLater(id: string | null): void {
  try {
    if (id === null) window.localStorage.removeItem(LATER_KEY);
    else window.localStorage.setItem(LATER_KEY, id);
    memory = null;
  } catch {
    memory = { id };
  }
  for (const l of listeners) l();
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  window.addEventListener('storage', listener);
  return () => {
    listeners.delete(listener);
    window.removeEventListener('storage', listener);
  };
}

/** Pages that show the question themselves when an answer is taken back. */
const undoneListeners = new Set<() => void>();

/** While mounted (and `active`), `onUndone` runs when an answer is taken back from its message. */
export function useUndone(active: boolean, onUndone: () => void): void {
  const run = useRef(onUndone);
  useEffect(() => {
    run.current = onUndone;
  });
  useEffect(() => {
    if (!active) return;
    const listener = () => run.current();
    undoneListeners.add(listener);
    return () => void undoneListeners.delete(listener);
  }, [active]);
}

/** The batch put off with «Non ancora» on this computer, or `null`. */
export function useLater(): string | null {
  return useSyncExternalStore(subscribe, readLater, () => null);
}

const code = (error: unknown) => (error instanceof ApiError ? error.code : null);

export const isPendingConflict = (error: unknown) => code(error) === 'labels_pending';
export const isAnsweredConflict = (error: unknown) => code(error) === 'labels_answered';

function pdfName(batch: LabelBatch): string {
  const d = new Date(batch.created_at * 1000);
  const p = (n: number) => String(n).padStart(2, '0');
  return `etichette-${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}.pdf`;
}

export interface UseBatches {
  batches: LabelBatch[];
  /** The batch waiting for its answer, if any: at most one per library. */
  pending: LabelBatch | null;
  /** The server answered 404: it does not know the batches yet. */
  oldServer: boolean;
  loading: boolean;
  /** Why the batches could not be read, when they could not (other than an old server). */
  error: unknown;
  /** Reads the batches again. */
  retry: () => void;
  /** Records the answer. Says what happened (a toast, with «Annulla») and returns whether the question is settled (also when somebody else did it). */
  answer: (batch: LabelBatch, answer: { redo: number[]; notOut: number[] }) => Promise<boolean>;
  /** Puts the batch back to waiting. Returns whether it worked; says «troppo tardi» when it is too late. */
  undo: (id: string) => Promise<boolean>;
  /** Throws the pending batch away: the queue and the sheet stay as they are. */
  discard: (id: string) => Promise<boolean>;
  /** Makes the PDF again, with this computer's shift, and opens it in the system reader. */
  openPdf: (batch: LabelBatch) => Promise<boolean>;
}

/**
 * The batches of the library (the PDFs made, the one that waits), and what can be done with them.
 * Every write invalidates the whole `useLabelsKey()` root: the queue, the count and the sheets follow.
 */
export function useBatches(): UseBatches {
  const client = useClient();
  const t = useT();
  const toast = useToast();
  const platform = usePlatform();
  const queryClient = useQueryClient();
  const key = useLabelsKey();
  const { offset } = useLabelsDevice();
  const batchesKey = [...key, 'batches'] as const;

  const query = useQuery({
    queryKey: batchesKey,
    retry: false,
    refetchOnWindowFocus: true,
    queryFn: async () => (await client.labelBatches()).batches,
  });
  const batches = query.data ?? [];
  const pending = batches.find((b) => b.status === 'pending') ?? null;

  const refresh = useCallback(() => queryClient.invalidateQueries({ queryKey: key }), [queryClient, key]);
  const fail = useCallback((error: unknown) => toast.show({ title: apiErrorMessage(t, error), tone: 'danger' }), [toast, t]);

  /** Somebody else got there first: say who, and show what the page really holds. */
  const alreadyAnswered = useCallback(
    async (id: string) => {
      await refresh();
      const who = queryClient.getQueryData<LabelBatch[]>(batchesKey)?.find((b) => b.id === id)?.answered_by;
      toast.show({ title: who ? t('labels.question.answeredBy', { name: who }) : t('labels.question.answeredByAnon'), tone: 'warn' });
    },
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [refresh, queryClient, toast, t, key[1]],
  );

  /**
   * A 404 means the batch is gone (thrown away elsewhere): read the page again, then say so.
   * Returns whether that settles the question.
   */
  const staleOrFail = useCallback(
    async (error: unknown): Promise<boolean> => {
      const gone = error instanceof ApiError && error.status === 404;
      if (gone) await refresh();
      fail(error);
      return gone;
    },
    [refresh, fail],
  );

  const undo = useCallback(
    async (id: string): Promise<boolean> => {
      try {
        await client.undoLabelBatch(id);
        writeLater(null);
        await refresh();
        // The question that comes back says it by itself, and a message would cover its answers.
        if (undoneListeners.size > 0) for (const l of undoneListeners) l();
        else toast.show({ title: t('labels.question.undone'), tone: 'ok' });
        return true;
      } catch (error) {
        if (code(error) === 'labels_not_last') {
          await refresh();
          toast.show({ title: t('labels.question.tooLate'), tone: 'warn' });
        } else fail(error);
        return false;
      }
    },
    [client, refresh, toast, t, fail],
  );

  const answer = useCallback(
    async (batch: LabelBatch, a: { redo: number[]; notOut: number[] }): Promise<boolean> => {
      try {
        const done = await client.answerLabelBatch(batch.id, { redo: a.redo, not_out: a.notOut });
        writeLater(null);
        await refresh();
        // What the server recorded: the labels of a sheet that did not come out are not among the good ones.
        const again = done.redo + done.not_out;
        toast.show({
          title:
            again > 0
              ? t('labels.question.doneRedo', { count: done.good, n: done.good, redo: again })
              : t('labels.question.done', { count: done.good, n: done.good }),
          tone: 'ok',
          action: { label: t('labels.question.undo'), onClick: () => void undo(batch.id) },
        });
        return true;
      } catch (error) {
        // Somebody else settled it: the question is gone either way, so the caller moves on.
        if (isAnsweredConflict(error)) {
          await alreadyAnswered(batch.id);
          return true;
        }
        return staleOrFail(error);
      }
    },
    [client, refresh, toast, t, undo, alreadyAnswered, staleOrFail],
  );

  const discard = useCallback(
    async (id: string): Promise<boolean> => {
      try {
        await client.discardLabelBatch(id);
        writeLater(null);
        await refresh();
        toast.show({ title: t('labels.question.discarded'), tone: 'neutral' });
        return true;
      } catch (error) {
        if (isAnsweredConflict(error)) {
          await alreadyAnswered(id);
          return true;
        }
        return staleOrFail(error);
      }
    },
    [client, refresh, toast, t, alreadyAnswered, staleOrFail],
  );

  const openPdf = useCallback(
    async (batch: LabelBatch): Promise<boolean> => {
      try {
        const bytes = await client.labelBatchPdf(batch.id, offset);
        await platform.openFile({ name: pdfName(batch), bytes, mime: 'application/pdf' });
        return true;
      } catch (error) {
        fail(error);
        return false;
      }
    },
    [client, platform, offset, fail],
  );

  return { batches, pending, oldServer: isOldServer(query.error), loading: query.isPending, error: isOldServer(query.error) || query.data !== undefined ? null : query.error, retry: () => void query.refetch(), answer, undo, discard, openPdf };
}
