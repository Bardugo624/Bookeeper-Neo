import { useEffect, useMemo, useRef, useState } from 'react';
import { Button, Input } from '@bookeeper/ui/base';
import { PillTabs } from '@bookeeper/ui/overlays';
import { useBridge, type LogLine, type ServerSummary } from '../../../bridge';
import { COPIED_MS, PageTitle } from '../../../kit';
import { useLocale, useT } from '../../../shell/i18n';
import { useServer } from '../../ServerLayout';
import { ServerGlyph } from '../overview/glyphs';
import styles from './LogsArea.module.css';

type Level = 'all' | 'issues';
type Source = 'server' | 'caddy' | '';

function timeOf(locale: string, at: string | null): string {
  const ms = at ? Date.parse(at) : Number.NaN;
  if (Number.isNaN(ms)) return '';
  return new Intl.DateTimeFormat(locale, { hour: '2-digit', minute: '2-digit', second: '2-digit', hour12: false }).format(ms);
}

/** The line as plain text, for «Copia» and the file: «21:14:02 INFO GET /api/v1/health 200». */
function lineText(locale: string, line: LogLine): string {
  const source = line.service === 'caddy' ? 'caddy · ' : '';
  return [timeOf(locale, line.at), line.level.toUpperCase(), `${source}${line.text}`].filter(Boolean).join(' ');
}

/** «Log»: the last 24 hours of the server and of Caddy, with the filters, search, «Copia» and «Salva in un file». */
export function LogsArea() {
  const server = useServer();
  return server ? <Logs server={server} /> : null;
}

function Logs({ server }: { server: ServerSummary }) {
  const t = useT();
  const locale = useLocale();
  const bridge = useBridge();
  const [lines, setLines] = useState<LogLine[] | null>(null);
  const [failed, setFailed] = useState(false);
  const [level, setLevel] = useState<Level>('all');
  const [source, setSource] = useState<Source>('');
  const [query, setQuery] = useState('');
  const [note, setNote] = useState<'copied' | 'saved' | 'saveError' | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  useEffect(() => () => clearTimeout(timer.current), []);

  const hasCaddy = server.address?.kind === 'caddy';

  useEffect(() => {
    let alive = true;
    bridge.logsFetch(server.id).then(
      (l) => alive && setLines(l),
      () => alive && setFailed(true),
    );
    return () => {
      alive = false;
    };
  }, [bridge, server.id]);

  const shown = useMemo(() => {
    const needle = query.trim().toLowerCase();
    return (lines ?? []).filter((l) => {
      if (level === 'issues' && l.level === 'info') return false;
      if (hasCaddy && source && l.service !== source) return false;
      return !needle || l.text.toLowerCase().includes(needle);
    });
  }, [lines, level, source, query, hasCaddy]);

  function say(next: 'copied' | 'saved' | 'saveError') {
    setNote(next);
    clearTimeout(timer.current);
    timer.current = setTimeout(() => setNote(null), COPIED_MS);
  }

  async function copy() {
    try {
      await bridge.copyText(shown.map((l) => lineText(locale, l)).join('\n'));
      say('copied');
    } catch {
      // Nothing was copied; the button stays as it was.
    }
  }

  async function save() {
    try {
      const path = await bridge.pickSavePath(`bookeeper-${server.id}-log.txt`);
      if (!path) return;
      await bridge.logsSave(server.id, path);
      say('saved');
    } catch {
      say('saveError');
    }
  }

  return (
    <div className={styles.page}>
      <PageTitle
        title={t('admin.views.logs')}
        subtitle={t(hasCaddy ? 'aserver.logs.subtitle' : 'aserver.logs.subtitleServer')}
        actions={
          <>
            <Button onClick={() => void copy()} aria-live="polite">
              <ServerGlyph name="copy" size={16} />
              {t(note === 'copied' ? 'aserver.logs.copied' : 'aserver.logs.copy')}
            </Button>
            <Button onClick={() => void save()} aria-live="polite">
              <ServerGlyph name="save" size={16} />
              {t(note === 'saved' ? 'aserver.logs.saved' : 'aserver.logs.save')}
            </Button>
          </>
        }
      />

      <div className={styles.filters}>
        <PillTabs
          size="sm"
          variant="segmented"
          label={t('aserver.logs.levelFilter')}
          value={level}
          onChange={(v) => setLevel(v as Level)}
          items={[
            { id: 'all', label: t('aserver.logs.all') },
            { id: 'issues', label: t('aserver.logs.issues') },
          ]}
        />
        {hasCaddy ? (
          <div role="group" aria-label={t('aserver.logs.sourceFilter')} className={styles.sources}>
            {(['server', 'caddy'] as const).map((id) => (
              // Both read as pressed while both are shown; pressing a pressed one turns it off, but never the last.
              <button
                key={id}
                type="button"
                className={styles.source}
                aria-pressed={source === '' || source === id}
                onClick={() =>
                  setSource((prev) => {
                    // Both are on when `source` is empty; the last one on cannot be turned off.
                    if (prev === '') return id === 'server' ? 'caddy' : 'server';
                    return prev === id ? prev : '';
                  })
                }
              >
                {t(`aserver.logs.${id}`)}
              </button>
            ))}
          </div>
        ) : null}
        <div className={styles.search}>
          <Input type="search" value={query} placeholder={t('aserver.logs.search')} aria-label={t('aserver.logs.search')} onChange={(e) => setQuery(e.target.value)} />
        </div>
      </div>

      {note === 'saveError' ? (
        <p role="alert" className={styles.alert}>
          {t('aserver.logs.saveError')}
        </p>
      ) : null}

      {failed ? (
        <p role="alert" className={styles.alert}>
          {t('aserver.logs.error')}
        </p>
      ) : (
        <div className={styles.log} role="log" aria-label={t('admin.views.logs')} tabIndex={0} aria-busy={lines === null || undefined}>
          {lines === null ? <p className={styles.empty}>{t('aserver.logs.loading')}</p> : null}
          {lines !== null && shown.length === 0 ? <p className={styles.empty}>{t('aserver.logs.empty')}</p> : null}
          {shown.map((l, i) => (
            <div key={i} className={styles.line} data-level={l.level}>
              <span className={styles.time}>{timeOf(locale, l.at)}</span>
              <span className={styles.level}>{l.level.toUpperCase()}</span>
              <span className={styles.message}>
                {l.service === 'caddy' ? 'caddy · ' : ''}
                {l.text}
              </span>
            </div>
          ))}
        </div>
      )}

      <p className={styles.note}>{t('aserver.logs.note')}</p>
    </div>
  );
}
