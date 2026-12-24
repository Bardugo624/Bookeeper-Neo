import { useEffect, useId, useRef, useState } from 'react';
import type { LabelBatch } from '@bookeeper/api';
import { Button, Icon, IconButton } from '@bookeeper/ui/base';
import { Menu } from '@bookeeper/ui/overlays';
import { useLocale, useT, type Translate } from '../../app';
import { apiErrorMessage } from '../../kit';
import { meterWords } from './sheetMath';
import { RedoDialog } from './RedoDialog';
import { useBatches } from './useBatches';
import styles from './PendingQuestion.module.css';

/** «oggi alle 18:40», «ieri alle 18:40», «il 14 novembre alle 18:40». */
function when(t: Translate, locale: string, at: number): string {
  const date = new Date(at * 1000);
  const now = new Date();
  const time = new Intl.DateTimeFormat(locale, { hour: '2-digit', minute: '2-digit' }).format(date);
  const day = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  const days = Math.round((day(now) - day(date)) / 86_400_000);
  if (days === 0) return t('labels.question.when.today', { time });
  if (days === 1) return t('labels.question.when.yesterday', { time });
  return t('labels.question.when.on', { date: new Intl.DateTimeFormat(locale, { day: 'numeric', month: 'long' }).format(date), time });
}

export interface PendingQuestionProps {
  /** The batch waiting for its answer. */
  batch: LabelBatch;
  /** Why the save of the PDF failed, when it did: the question says so and «Apri il PDF» recovers it. */
  error?: unknown;
  /** A change of this number (above 0) moves the focus to the question, and announces it. */
  focusToken?: number;
  /** The question took the focus: the request is spent. */
  onFocused?: () => void;
  /** «Non ancora». */
  onLater: () => void;
  /** The batch was answered or thrown away from here: the page may move the focus. */
  onAnswered: () => void;
}

/** «Le hai stampate?»: who made the PDF and when, where the labels fall, and the ways to answer. */
export function PendingQuestion({ batch, error = null, focusToken = 0, onFocused, onLater, onAnswered }: PendingQuestionProps) {
  const t = useT();
  const locale = useLocale();
  const batches = useBatches();
  const titleId = useId();
  const textId = useId();
  const root = useRef<HTMLDivElement>(null);
  const [busy, setBusy] = useState(false);
  const [opening, setOpening] = useState(false);
  const [redoing, setRedoing] = useState(false);
  const [announce, setAnnounce] = useState('');
  const num = (n: number) => n.toLocaleString(locale);

  const words = meterWords(batch.format, batch.first_cell, batch.count);
  const where = t(words.key, { ...words.values, n: num(words.values.n ?? 0) });
  const textValues = { count: batch.count, n: num(batch.count), when: when(t, locale, batch.created_at), who: batch.created_by ?? '' };
  const text = batch.created_by ? t('labels.question.text', textValues) : t('labels.question.textAnon', textValues);

  // The focus goes to the question, which reads itself out. The timeout lets a closing dialog give its focus back first.
  useEffect(() => {
    if (focusToken <= 0) return;
    // The bar is always in view: without `preventScroll` the page would jump to its place at the end.
    const go = () => root.current?.focus({ preventScroll: true });
    go();
    const id = window.setTimeout(() => {
      go();
      setAnnounce(`${t('labels.question.title')} ${text}`);
      onFocused?.();
    }, 0);
    return () => window.clearTimeout(id);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [focusToken]);

  const openPdf = async () => {
    setOpening(true);
    await batches.openPdf(batch);
    setOpening(false);
  };

  const run = async (job: () => Promise<boolean>, after?: () => void) => {
    setBusy(true);
    const done = await job();
    setBusy(false);
    if (done) after?.();
  };

  return (
    <div ref={root} className={styles.question} role="group" aria-labelledby={titleId} aria-describedby={textId} tabIndex={-1} data-testid="pending-question">
      <span className={styles.fileTile} aria-hidden="true" data-testid="file-tile">
        <Icon name="file" size={20} />
      </span>
      <div className={styles.ask}>
        <p id={titleId} className={styles.title}>
          {t('labels.question.title')}
        </p>
        <p id={textId} className={styles.text}>
          {text}
        </p>
        <p className={styles.text}>
          {where}
          {' · '}
          <button type="button" className={styles.link} disabled={busy || opening} onClick={() => void openPdf()}>
            {t('labels.question.openPdf')}
          </button>
        </p>
        {error ? (
          <p role="alert" className={styles.error}>
            {t('labels.question.failed', { error: apiErrorMessage(t, error) })}
          </p>
        ) : null}
      </div>
      <div className={styles.answers}>
        <Menu
          trigger={<IconButton icon="more" size="sm" label={t('labels.question.more')} disabled={busy} />}
          items={[
            {
              id: 'discard',
              label: t('labels.question.discard'),
              onSelect: () => void run(() => batches.discard(batch.id), onAnswered),
            },
          ]}
        />
        <Button variant="secondary" disabled={busy} onClick={onLater}>
          {t('labels.question.notYet')}
        </Button>
        <Button variant="secondary" disabled={busy} onClick={() => setRedoing(true)}>
          {t('labels.question.someRedo')}
        </Button>
        <Button
          variant="primary"
          icon="check"
          loading={busy}
          loadingLabel={t('labels.question.working')}
          onClick={() => void run(() => batches.answer(batch, { redo: [], notOut: [] }), onAnswered)}
        >
          {t('labels.question.yes')}
        </Button>
      </div>
      <p role="status" className={styles.srOnly}>
        {announce}
      </p>
      {redoing ? <RedoDialog batch={batch} onClose={() => setRedoing(false)} onAnswered={onAnswered} /> : null}
    </div>
  );
}
