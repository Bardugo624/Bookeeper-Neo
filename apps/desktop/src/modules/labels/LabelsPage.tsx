import { useEffect, useMemo, useRef, useState } from 'react';
import { useNavigate, useSearchParams } from 'react-router';
import { useIsFetching, useQuery } from '@tanstack/react-query';
import { Button, EmptyState, IconButton, Skeleton } from '@bookeeper/ui/base';
import { PillTabs, Select } from '@bookeeper/ui/overlays';
import type { LabelBatch, LabelEntriesRequest } from '@bookeeper/api';
import { useLocale, useT } from '../../app';
import { ErrorState, PageHeader } from '../../kit';
import { ReprintDialog, type ReprintChoice } from './ReprintDialog';
import { useClient } from '../../session';
import { useReducedMotion } from '../tour/useReducedMotion';
import { CalibrateDialog } from './CalibrateDialog';
import { FirstUse } from './FirstUse';
import { HistoryList } from './HistoryList';
import { PreviewDialog } from './PreviewDialog';
import { StartedSheet } from './StartedSheet';
import { QueueList } from './QueueList';
import { useLabelSheets } from './useLabelSheets';
import { SheetBar } from './SheetBar';
import { useBatches, useLater, useUndone, writeLater } from './useBatches';
import { useToastLift } from './useToastLift';
import {
  buildGroups,
  isOldServer,
  selectedItems,
  unitsOf,
  unplacedKeys,
  useLabelsData,
  useLabelsKey,
  type Group,
  type GroupId,
  type LabelsData,
} from './useLabelsQueue';
import styles from './LabelsPage.module.css';

const ALL = 'all';

/** `--bk-dur-fast`: how long a printed row takes to fade before the list drops it. */
const FADE_MS = 150;

/** `?books=a,b` → the ids; `null` when the page shows the queue. */
function pickedIds(param: string | null): string[] | null {
  if (param === null) return null;
  const ids = param.split(',').map((s) => s.trim()).filter(Boolean);
  return ids.length > 0 ? ids : null;
}

/**
 * What the address chose, if anything: `?books=a,b` or `?batch=id`. One request for every way to choose
 * (`?shelf=` joins here), so the page has one list for all of them; `null` is the queue.
 */
function choiceOf(params: URLSearchParams): LabelEntriesRequest | null {
  const books = pickedIds(params.get('books'));
  if (books) return { books };
  const batch = params.get('batch')?.trim();
  if (batch) return { batch };
  const shelf = params.get('shelf')?.trim();
  if (!shelf) return null;
  // `rows` absent is every row; `what` absent is the books and the rows' labels.
  const rows = (params.get('rows') ?? '').split(',').map(Number).filter((n) => Number.isInteger(n) && n >= 1);
  const what = new Set((params.get('what') ?? 'books,rows').split(','));
  return {
    shelf: { shelf_id: shelf, rows: rows.length > 0 ? [...new Set(rows)].sort((a, b) => a - b) : null, books: what.has('books'), row_labels: what.has('rows'), shelf_label: what.has('shelf') },
  };
}

/** The address of a choice made in «Ristampa un mobile». */
function shelfAddress(c: ReprintChoice): string {
  const next = new URLSearchParams({ shelf: c.shelfId });
  if (c.rows) next.set('rows', c.rows.join(','));
  next.set('what', [c.books && 'books', c.rowLabels && 'rows', c.shelfLabel && 'shelf'].filter(Boolean).join(','));
  return `/labels?${next.toString().replace(/%2C/g, ',')}`;
}

function useShelfNames() {
  const client = useClient();
  const key = useLabelsKey();
  return useQuery({ queryKey: [...key, 'shelves'], retry: false, queryFn: () => client.listShelves() });
}

/** The page; its body restarts (everything ticked again) whenever the mode or the picked books change. */
export function LabelsPage() {
  const [params] = useSearchParams();
  const choice = choiceOf(params);
  return <LabelsBody key={choice === null ? 'queue' : JSON.stringify(choice)} />;
}

function LabelsBody() {
  const t = useT();
  const locale = useLocale();
  const navigate = useNavigate();
  const [params, setParams] = useSearchParams();
  const choice = choiceOf(params);
  const picked = choice !== null;
  const history = !picked && params.get('tab') === 'history';
  const { data, isPending, error, refetch } = useLabelsData(choice);
  // A server that does not know the shared sheets is too old for the page: it says so instead of working by halves.
  const sheetsOldServer = useLabelSheets().oldServer;

  // Explicit choices per entry (true = ticked). Everything else follows its start state: ticked, except the books
  // without a place; a book that gains or loses its place keeps the user's choice, not an inverted one.
  const [overrides, setOverrides] = useState<ReadonlyMap<string, boolean>>(new Map());
  const unticked = useMemo(() => (data ? unplacedKeys(data, picked) : new Set<string>()), [data, picked]);
  const off = useMemo(() => {
    const keys = new Set(unticked);
    for (const [k, on] of overrides) {
      if (on) keys.delete(k);
      else keys.add(k);
    }
    return keys as ReadonlySet<string>;
  }, [unticked, overrides]);
  // The sheet bar floats: the list keeps its real height as scroll margin, so focus never ends under it.
  const pageRef = useRef<HTMLDivElement>(null);
  const footRef = useRef<HTMLDivElement>(null);

  const [open, setOpen] = useState<ReadonlySet<GroupId>>(new Set());
  const [pickedUnit, setUnit] = useState<string | null>(null);

  const units = useMemo(() => (data ? unitsOf(data) : []), [data]);
  const unit = !picked && units.some((u) => u.shelfId === pickedUnit) ? pickedUnit : null;
  const groups = useMemo(() => (data ? buildGroups(data, picked, unit) : []), [data, picked, unit]);
  const items = useMemo(() => selectedItems(groups, off), [groups, off]);
  // The batch waiting for its answer: the bar asks «Le hai stampate?» (or, after «Non ancora» on this computer, shows a line).
  const batches = useBatches();
  const pending = batches.pending;
  const later = useLater() === pending?.id;
  // The failed save is bound to the batch it left waiting (`id` is `null` until that batch shows up).
  const [questionFault, setQuestionFault] = useState<{ error: unknown; id: string | null } | null>(null);
  if (questionFault) {
    if (pending && questionFault.id === null) setQuestionFault({ ...questionFault, id: pending.id });
    else if (questionFault.id !== null && questionFault.id !== pending?.id) setQuestionFault(null);
  }
  const questionError = questionFault?.error ?? null;
  // Moves the focus to the question: only after something done here, never just for opening the page.
  // A request is consumed by the question that honours it, so a question that shows up later does not take the focus.
  const [focusToken, setFocusToken] = useState(0);
  const [focusDone, setFocusDone] = useState(0);
  const labelsKey = useLabelsKey();
  // The queue and the batches are refetched one by one: the page waits for all of them before it compares.
  const fetching = useIsFetching({ queryKey: labelsKey }) > 0;
  const listRef = useRef<HTMLDivElement>(null);
  // Printed rows leave in two steps: they fade (`leaving`) on the list as it was when the question opened, then go.
  const reduced = useReducedMotion();
  const [asked, setAsked] = useState<{ groups: Group[]; unit: string | null } | null>(null);
  const [fading, setFading] = useState<{ groups: Group[]; keys: ReadonlySet<string> } | null>(null);
  const asking = pending !== null && !later;
  const [wasAsking, setWasAsking] = useState(asking);
  if (asking !== wasAsking) {
    setWasAsking(asking);
    if (asking) setAsked({ groups, unit });
  } else if (asked && asking && asked.unit !== unit) {
    // The filter moved while the question is open: what it hides is not «printed», so start from this list.
    setAsked({ groups, unit });
  } else if (asked && !asking && !fetching) {
    // The answer is in everywhere: what the queue lost since the question opened is what was printed.
    const now = new Set(groups.flatMap((g) => g.entries.map((e) => e.key)));
    const gone = new Set(asked.groups.flatMap((g) => g.entries.map((e) => e.key)).filter((k) => !now.has(k)));
    if (gone.size > 0 && !reduced) setFading({ groups: asked.groups, keys: gone });
    setAsked(null);
  }
  // The queue can arrive after the question did (an undo): once everything is read, start from the list as it is.
  useEffect(() => {
    if (!asking || fetching) return;
    // Compared by content: the groups are rebuilt on every read, even when nothing changed.
    const sign = (gs: Group[]) => gs.flatMap((g) => g.entries.map((e) => e.key)).join('\n');
    setAsked((a) => (a && sign(a.groups) !== sign(groups) ? { groups, unit } : a));
  }, [asking, fetching, groups, unit]);
  useEffect(() => {
    if (!fading) return;
    const id = window.setTimeout(() => setFading(null), FADE_MS);
    return () => window.clearTimeout(id);
  }, [fading]);
  const hasFoot = !history && data !== undefined && (!(data.entries ? data.entries.length === 0 : data.books.length === 0 && data.rows.length === 0) || pending !== null);
  useEffect(() => {
    const page = pageRef.current;
    const bar = footRef.current?.firstElementChild;
    if (!page || !bar || typeof ResizeObserver === 'undefined') return;
    const measure = () => page.style.setProperty('--labels-foot-h', `${Math.ceil(bar.getBoundingClientRect().height)}px`);
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(bar);
    return () => observer.disconnect();
  }, [hasFoot]);
  const [previewing, setPreviewing] = useState(false);
  const [calibrating, setCalibrating] = useState(false);

  const firstUse = !picked && data !== undefined && data.lastPrintedAt === null && (data.books.length > 0 || data.rows.length > 0);
  const shelves = useShelfNames();
  // «Ristampa un mobile» is open while the address has `reprint`; closing it takes the parameter away.
  const cabinets = useMemo(() => [...(shelves.data?.items ?? [])].sort((a, b) => a.label_code - b.label_code), [shelves.data]);
  const reprint = params.get('reprint');
  const closeReprint = () => {
    const next = new URLSearchParams(params);
    next.delete('reprint');
    setParams(next, { replace: true });
  };

  // «Anteprima» and «Rispondi» bring back the question: otherwise the same labels would come out twice.
  const askAgain = () => {
    writeLater(null);
    setFocusToken((n) => n + 1);
  };
  // «Annulla» in the message brings the question back, with the focus on it.
  useUndone(!history, () => setFocusToken((n) => n + 1));
  useToastLift(pageRef, footRef, hasFoot);
  // After the answer the focus goes back to the list, or to the title when the queue is empty.
  const [refocus, setRefocus] = useState(false);
  const answered = () => {
    setFocusDone(focusToken);
    setRefocus(true);
  };
  const queueEmpty = data !== undefined && data.books.length === 0 && data.rows.length === 0;
  useEffect(() => {
    // Waits for the page to settle: the question gone, the printed rows done fading.
    if (!refocus || asking || fading || asked) return;
    setRefocus(false);
    const target = !queueEmpty && listRef.current ? listRef.current : pageRef.current?.querySelector<HTMLElement>('h1');
    if (target) {
      target.tabIndex = -1;
      // The list is on screen already: only the title may need the scroll.
      target.focus({ preventScroll: target === listRef.current });
    }
  }, [refocus, asking, fading, asked, queueEmpty]);

  const toggleEntry = (key: string) =>
    setOverrides((prev) => new Map(prev).set(key, off.has(key)));
  const toggleGroup = (group: Group) =>
    setOverrides((prev) => {
      const next = new Map(prev);
      const allOn = group.entries.every((e) => !off.has(e.key));
      for (const e of group.entries) next.set(e.key, !allOn);
      return next;
    });
  const toggleOpen = (id: GroupId) =>
    setOpen((prev) => {
      const next = new Set(prev);
      if (!next.delete(id)) next.add(id);
      return next;
    });

  const showTab = (id: string) => {
    const next = new URLSearchParams(params);
    if (id === 'history') next.set('tab', 'history');
    else next.delete('tab');
    setParams(next);
  };
  // «Rispondi»: back to the queue, where the question opens and takes the focus.
  const reply = () => {
    showTab('queue');
    askAgain();
  };

  // It does not need the queue: the address opens it also when the queue cannot be read.
  const reprintDialog =
    reprint !== null && cabinets.length > 0 ? (
      <ReprintDialog shelves={cabinets} initial={reprint} onClose={closeReprint} onContinue={(c) => navigate(shelfAddress(c))} />
    ) : null;

  if (error || sheetsOldServer) {
    return (
      <div className={styles.page}>
        <PageHeader title={t('labels.nav')} />
        {sheetsOldServer || (!picked && isOldServer(error)) ? (
          <EmptyState icon="alert" title={t('labels.oldServer.title')} text={t('labels.oldServer.text')} />
        ) : (
          <ErrorState error={error} onRetry={refetch} />
        )}
        {sheetsOldServer ? null : reprintDialog}
      </div>
    );
  }
  if (isPending || !data) {
    return (
      <div className={styles.page}>
        <PageHeader title={t('labels.nav')} />
        <div role="status" className={styles.skeletons}>
          <span className={styles.srOnly}>{t('labels.loading')}</span>
          {[0, 1].map((g) => (
            <div key={g} className={styles.skeletonGroup}>
              <Skeleton shape="line" width={160} />
              <Skeleton height={140} />
            </div>
          ))}
        </div>
      </div>
    );
  }

  const num = (n: number) => n.toLocaleString(locale);
  const empty = data.entries ? data.entries.length === 0 : data.books.length === 0 && data.rows.length === 0;
  const last = data.lastPrintedAt;
  const lastText = (kind: 'last' | 'empty') => {
    if (last === null) return null;
    const date = new Date(last * 1000);
    const now = new Date();
    const today = date.toDateString() === now.toDateString();
    if (today) return t(kind === 'last' ? 'labels.header.lastToday' : 'labels.header.emptyToday');
    const day = new Intl.DateTimeFormat(locale, { day: 'numeric', month: 'long' }).format(date);
    return t(kind === 'last' ? 'labels.header.lastOn' : 'labels.header.emptyOn', { date: day });
  };

  let count: string;
  const chosen = data.entries?.length ?? data.books.length;
  if (picked) {
    count = t('labels.header.picked', { count: chosen, n: num(chosen) });
  } else if (empty) {
    count = lastText('empty') ?? t('labels.header.emptyNever');
  } else if (last === null) {
    const books = t('labels.counts.books', { count: data.books.length, n: num(data.books.length) });
    const rows = t('labels.counts.rows', { count: data.rows.length, n: num(data.rows.length) });
    const items = data.books.length === 0 ? rows : data.rows.length === 0 ? books : t('labels.header.and', { a: books, b: rows });
    count = t('labels.header.firstUse', { items });
  } else {
    count = [t('labels.header.toPrint', { n: num(data.books.length + data.rows.length) }), lastText('last')].join(' · ');
  }

  const filterOptions = [{ value: ALL, label: t('labels.filter.all') }, ...units.map((u) => ({ value: u.shelfId, label: `${u.labelCode} · ${u.name}` }))];

  function shelfTitle(): string {
    const name = data?.shelfName ?? cabinets.find((c) => c.id === choice?.shelf?.shelf_id)?.name ?? '';
    const rows = choice?.shelf?.rows;
    if (!rows) return t('labels.picked.shelf', { name, total: num(chosen) });
    const list = new Intl.ListFormat(locale, { style: 'long', type: 'conjunction' }).format(rows.map(String));
    return t('labels.picked.shelfRows', { name, rows: list, total: num(chosen), count: rows.length });
  }
  const pickedBatch: LabelBatch | undefined = choice?.batch ? batches.batches.find((b) => b.id === choice.batch) : undefined;
  const pickedTitle = !picked
    ? ''
    : choice.batch
      ? pickedBatch
        ? t('labels.picked.batch', {
            date: new Intl.DateTimeFormat(locale, { day: 'numeric', month: 'long' }).format(new Date(pickedBatch.created_at * 1000)),
            count: chosen,
          })
        : t('labels.picked.batchBare', { count: chosen })
      : choice.shelf
        ? shelfTitle()
        : t('labels.picked.title', { count: chosen });

  let body;
  if (history) {
    body = <HistoryList onReply={reply} onReprint={(b) => navigate(`/labels?batch=${encodeURIComponent(b.id)}`)} />;
  } else if (picked && chosen === 0) {
    body = <EmptyState icon="tags" title={pickedTitle} text={t(choice.batch ? 'labels.picked.noneBatch' : choice.shelf ? 'labels.picked.noneShelf' : 'labels.picked.none')} />;
  } else if (!picked && empty && !fading) {
    body = (
      <>
        <EmptyState icon="tags" title={t('labels.empty.title')} text={t('labels.empty.text')} />
        <StartedSheet />
      </>
    );
  } else {
    body = (
      <>
        {firstUse ? <FirstUse units={units} shelves={shelves.data?.items} selected={unit} onPick={setUnit} /> : null}
        <div ref={listRef} className={styles.list} tabIndex={-1}>
        <QueueList groups={fading?.groups ?? (asked && !asking ? asked.groups : groups)} leaving={fading?.keys} chosenHint={choice?.batch ? t('labels.groups.batchHint') : choice?.shelf ? t('labels.groups.newHint') : undefined} unitName={units.find((u) => u.shelfId === unit)?.name ?? null} off={off} open={open} onToggleEntry={toggleEntry} onToggleGroup={toggleGroup} onToggleOpen={toggleOpen} />
        </div>
      </>
    );
  }

  return (
    <div className={styles.page} ref={pageRef}>
      <PageHeader
        title={t('labels.nav')}
        count={count}
        actions={
          <>
            {cabinets.length > 0 ? (
              <Button variant="secondary" icon="printer" onClick={() => setParams(new URLSearchParams({ ...Object.fromEntries(params), reprint: cabinets[0]!.id }))}>
                {t('labels.reprint.action')}
              </Button>
            ) : null}
            <Button variant="secondary" icon="ruler" onClick={() => setCalibrating(true)}>
              {t('labels.header.calibrate')}
            </Button>
          </>
        }
      />
      {picked ? (
        <div className={styles.picked}>
          <span className={styles.pickedText}>{pickedTitle}</span>
          <IconButton icon="close" size="sm" label={t('labels.picked.back')} onClick={() => navigate('/labels')} />
        </div>
      ) : null}
      {picked && chosen > 0 && (data.missing ?? 0) > 0 ? (
        <p role="status" className={styles.missing}>
          {t('labels.picked.missing', { count: data.missing ?? 0, n: num(data.missing ?? 0) })}
        </p>
      ) : null}
      {!picked ? (
        <PillTabs
          items={[
            { id: 'queue', label: t('labels.tabs.queue', { n: num(data.books.length + data.rows.length) }) },
            { id: 'history', label: t('labels.tabs.history') },
          ]}
          value={history ? 'history' : 'queue'}
          label={t('labels.tabs.label')}
          onChange={showTab}
        />
      ) : null}
      {!picked && !history && units.length > 0 ? (
        <div className={styles.filter}>
          <span className={styles.filterLabel}>{t('labels.filter.label')}</span>
          <Select
            aria-label={t('labels.filter.label')}
            options={filterOptions}
            value={unit ?? ALL}
            onValueChange={(v) => setUnit(v === ALL ? null : v)}
          />
        </div>
      ) : null}
      {body}
      {!history && (!empty || pending) ? (
        <div ref={footRef} className={styles.foot}>
          <SheetBar
            items={items}
            pending={pending}
            later={later}
            error={questionError}
            focusToken={focusToken > focusDone ? focusToken : 0}
            onFocused={() => setFocusDone(focusToken)}
            onPreview={() => (pending ? askAgain() : setPreviewing(true))}
            onLater={() => pending && writeLater(pending.id)}
            onReply={askAgain}
            onAnswered={answered}
          />
        </div>
      ) : null}
      {previewing ? (
        <PreviewDialog
          items={items}
          onClose={() => setPreviewing(false)}
          onPending={(result) => {
            setQuestionFault('error' in result && result.error ? { error: result.error, id: null } : null);
            writeLater(null);
            setFocusToken((n) => n + 1);
          }}
          onCalibrate={() => setCalibrating(true)}
        />
      ) : null}
      {reprintDialog}
      <CalibrateDialog open={calibrating} onClose={() => setCalibrating(false)} />
    </div>
  );
}

export type { LabelsData };
