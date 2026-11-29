import { useEffect, useId, useRef } from 'react';
import { Icon } from '@bookeeper/ui/base';
import { useT, type Translate } from '../../app';
import { cx } from '../../kit/cx';
import type { Entry, Group, GroupId } from './useLabelsQueue';
import styles from './QueueList.module.css';

/** Entries shown before «Altri N» opens the rest of a group. */
export const COLLAPSED_ROWS = 3;

interface BoxProps {
  label: string;
  state: boolean | 'mixed';
  onToggle(): void;
}

/** The checkbox of the books list, with a third state for groups that are partly ticked. */
function Box({ label, state, onToggle }: BoxProps) {
  const ref = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (ref.current) ref.current.indeterminate = state === 'mixed';
  }, [state]);
  return (
    <input
      ref={ref}
      type="checkbox"
      aria-label={label}
      aria-checked={state === 'mixed' ? 'mixed' : undefined}
      checked={state === true}
      className={styles.box}
      onChange={() => {}}
      onClick={onToggle}
    />
  );
}

/** «9 · 1»: the cabinet code and the shelf, as on the label. */
const place = (code: number, row: number) => `${code} · ${row}`;

function entryTitle(e: Entry, t: Translate): string {
  return e.kind === 'book' ? e.book.title : t('labels.row.title', { name: e.row.shelf_name, row: e.row.row });
}

function Place({ e }: { e: Entry }) {
  const t = useT();
  if (e.kind === 'row') return <span className={styles.place}>{place(e.row.label_code, e.row.row)}</span>;
  const now = e.book.location ? place(e.book.location.label_code, e.book.location.row) : t('labels.row.unplaced');
  const was = e.book.printed;
  if (e.book.reason !== 'moved' || !was) {
    return <span className={cx(styles.place, !e.book.location && styles.unplaced)}>{now}</span>;
  }
  const old = was.label_code != null && was.row != null ? place(was.label_code, was.row) : t('labels.row.unplaced');
  return (
    <span className={styles.place}>
      <s className={styles.old}>{old}</s>
      <span className={styles.arrow} aria-hidden>
        <Icon name="arrowRight" size={14} />
      </span>
      <span className={styles.sr}>{t('labels.row.was', { old, now })}</span>
      <span aria-hidden>{now}</span>
    </span>
  );
}

function Row({ e, on, leaving, onToggle }: { e: Entry; on: boolean; leaving: boolean; onToggle(): void }) {
  const t = useT();
  const title = entryTitle(e, t);
  const sub = e.kind === 'book' ? e.book.authors.join(', ') : (e.row.room_name ?? t('labels.row.sub'));
  const number =
    e.kind === 'row'
      ? ''
      : e.book.progressive_number != null
        ? t('labels.row.number', { n: e.book.progressive_number })
        : t('labels.row.newNumber');
  return (
    <li className={styles.row} data-leaving={leaving ? 'true' : undefined}>
      <Box label={t('labels.row.select', { title })} state={on} onToggle={onToggle} />
      <span className={styles.text}>
        <span className={styles.title}>{title}</span>
        {sub ? <span className={styles.sub}>{sub}</span> : null}
      </span>
      <Place e={e} />
      <span className={styles.number}>{number}</span>
    </li>
  );
}

export interface QueueListProps {
  groups: Group[];
  /** Name of the cabinet picked in the filter; it leads the hint of «Senza etichetta». */
  unitName?: string | null;
  /** Keys of the entries that are not ticked. */
  off: ReadonlySet<string>;
  /** Keys of the printed entries that fade out before the list drops them. */
  leaving?: ReadonlySet<string>;
  open: ReadonlySet<GroupId>;
  onToggleEntry(key: string): void;
  onToggleGroup(group: Group): void;
  onToggleOpen(id: GroupId): void;
}

function GroupSection({ group, unitName, off, leaving, open, onToggleEntry, onToggleGroup, onToggleOpen }: QueueListProps & { group: Group }) {
  const t = useT();
  const headId = useId();
  const total = group.entries.length;
  const ticked = group.entries.filter((e) => !off.has(e.key)).length;
  const state: boolean | 'mixed' = ticked === 0 ? false : ticked === total ? true : 'mixed';
  const title = t(`labels.groups.${group.id}`);
  const expanded = open.has(group.id);
  const shown = expanded ? group.entries : group.entries.slice(0, COLLAPSED_ROWS);
  const hidden = total - shown.length;
  return (
    <section aria-labelledby={headId} className={styles.group}>
      <div className={styles.head}>
        <Box label={t('labels.groups.select', { title })} state={state} onToggle={() => onToggleGroup(group)} />
        <h2 id={headId} className={styles.headTitle}>
          {title}
        </h2>
        <span className={styles.headCount}>{total}</span>
        <span className={styles.hint}>{group.id === 'new' && unitName ? t('labels.groups.newHintUnit', { unit: unitName }) : t(`labels.groups.${group.id}Hint`)}</span>
      </div>
      <ul className={styles.list} aria-labelledby={headId}>
        {shown.map((e) => (
          <Row key={e.key} e={e} on={!off.has(e.key)} leaving={leaving?.has(e.key) ?? false} onToggle={() => onToggleEntry(e.key)} />
        ))}
        {hidden > 0 || (expanded && total > COLLAPSED_ROWS) ? (
          <li className={styles.moreRow}>
            <button type="button" className={styles.more} aria-expanded={expanded} onClick={() => onToggleOpen(group.id)}>
              {expanded ? t('labels.groups.less') : t('labels.groups.more', { count: hidden })}
            </button>
          </li>
        ) : null}
      </ul>
    </section>
  );
}

export function QueueList(props: QueueListProps) {
  return (
    <div className={styles.groups}>
      {props.groups.map((g) => (
        <GroupSection key={g.id} {...props} group={g} />
      ))}
    </div>
  );
}
