import { useCallback } from 'react';
import { useMutation, useQuery, useQueryClient, type QueryClient } from '@tanstack/react-query';
import type { LabelSheet } from '@bookeeper/api';
import { clearLegacyCells, readDevice, useLabelsDevice } from './labelsDevice';
import { FORMATS, FORMAT_IDS, type FormatId } from './sheetMath';
import { isOldServer, useLabelsKey } from './useLabelsQueue';
import { useToast } from '@bookeeper/ui/overlays';
import { useT } from '../../app';
import { apiErrorMessage } from '../../kit';
import { useClient } from '../../session';

const empty = (format: FormatId): LabelSheet => ({ format, next_cell: 1, updated_at: null, updated_by: null });

const clamp = (n: number, format: FormatId) => Math.min(FORMATS[format].perSheet, Math.max(1, Math.trunc(n)));

export interface UseLabelSheets {
  /** The sheet in hand, for the format of this computer: always there (`next_cell` 1 until the server answers). */
  sheet: LabelSheet;
  /** One per format. */
  sheets: LabelSheet[];
  /** Saves at once: the value shows before the server answers, and goes back if the save fails. */
  setNextCell: (n: number, format?: FormatId) => void;
  saving: boolean;
  /** The failed save, else the failed read. */
  error: unknown;
  /** The server answered 404 to the read: it does not know the shared sheets yet. */
  oldServer: boolean;
  loading: boolean;
  /** Reads the sheets again (the preview does it on opening). */
  refetch: () => void;
}

/**
 * The started sheet, one per format, shared by every computer of the library. The first time, the cells this computer
 * remembered in `localStorage` go to the server, unless it already has a sheet for that format.
 */
export function useLabelSheets(): UseLabelSheets {
  const client = useClient();
  const t = useT();
  const toast = useToast();
  const key = useLabelsKey();
  const queryClient = useQueryClient();
  const { format } = useLabelsDevice();
  const queryKey = [...key, 'sheets'] as const;
  const mutationKey = [...key, 'sheets', 'save'] as const;

  const query = useQuery({
    queryKey,
    retry: false,
    refetchOnWindowFocus: true,
    queryFn: async () => {
      let sheets = (await client.labelSheets()).sheets;
      const legacy = readDevice().nextCell;
      const handOver = FORMAT_IDS.filter((f) => legacy[f] > 1 && (sheets.find((s) => s.format === f)?.updated_at ?? null) === null);
      if (FORMAT_IDS.some((f) => legacy[f] > 1)) {
        try {
          const done = await Promise.all(handOver.map((f) => client.setLabelSheet(f, legacy[f], true)));
          sheets = sheets.map((s) => done.find((d) => d.format === s.format) ?? s);
          clearLegacyCells();
        } catch {
          // Offline or refused: this computer keeps what it remembers and tries again next time.
        }
      }
      return sheets;
    },
  });

  const save = useMutation({
    mutationKey,
    mutationFn: ({ n, f }: { n: number; f: FormatId; before: LabelSheet }) => client.setLabelSheet(f, n),
    onSuccess: (sheet) => {
      // Only the last save of a burst settles the cache: an earlier answer would flicker the value back.
      if (queryClient.isMutating({ mutationKey }) <= 1) patch(queryClient, queryKey, sheet);
    },
    onError: (error, { before }) => {
      patch(queryClient, queryKey, before);
      // Said by a toast too: the component that asked (the print question) may be gone by now.
      toast.show({ title: apiErrorMessage(t, error), tone: 'danger' });
    },
    onSettled: () => {
      if (queryClient.isMutating({ mutationKey }) <= 1) void queryClient.invalidateQueries({ queryKey });
    },
  });

  const { mutate, reset } = save;
  const setNextCell = useCallback(
    (n: number, f: FormatId = format) => {
      const value = clamp(n, f);
      // Optimistic: written before the request leaves, so the screen never waits.
      const current = find(queryClient.getQueryData<LabelSheet[]>(queryKey), f);
      patch(queryClient, queryKey, { ...current, next_cell: value });
      reset();
      mutate({ n: value, f, before: current });
    },
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [format, queryClient, mutate, reset, key[1]],
  );

  const sheets = FORMAT_IDS.map((f) => find(query.data, f));
  return {
    sheet: find(query.data, format),
    sheets,
    setNextCell,
    saving: save.isPending,
    error: save.error ?? query.error,
    oldServer: isOldServer(query.error),
    loading: query.isPending,
    refetch: () => void query.refetch(),
  };
}

function find(sheets: LabelSheet[] | undefined, format: FormatId): LabelSheet {
  return sheets?.find((s) => s.format === format) ?? empty(format);
}

function patch(queryClient: QueryClient, queryKey: readonly unknown[], sheet: LabelSheet) {
  queryClient.setQueryData<LabelSheet[]>(queryKey, (old) => {
    const base = old ?? FORMAT_IDS.map(empty);
    return base.map((s) => (s.format === sheet.format ? sheet : s));
  });
}
