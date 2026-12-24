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
  /** Absent when the row around it takes the click: the click then bubbles up and toggles once. */
  onToggle?(): void;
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
  if (e.kind === 'book') return e.book.title;
  if (e.kind === 'shelf') return t('labels.row.shelfTitle', { name: e.shelf.shelf_name });
  return t('labels.row.title', { name: e.row.shelf_name, row: e.row.row });
}

function Place({ e }: { e: Entry }) {
  const t = useT();
  if (e.kind === 'row') {
    return (
      <span className={styles.place}>
        <span className={styles.cabinet}>{e.row.shelf_name}</span>
        <span className={styles.code}>{place(e.row.label_code, e.row.row)}</span>
      </span>
    );
  }
  if (e.kind === 'shelf') {
    return (
      <span className={styles.place}>
        <span className={styles.cabinet}>{e.shelf.shelf_name}</span>
        <span className={styles.code}>{e.shelf.label_code}</span>
      </span>
    );
  }
  const loc = e.book.location;
  const now = loc ? place(loc.label_code, loc.row) : t('labels.row.unplaced');
  const name = loc ? (
    <span className={styles.cabinet}>{loc.shelf_name}</span>
  ) : null;
  const was = e.book.printed;
  if (e.book.reason !== 'moved' || !was) {
    return (
      <span className={cx(styles.place, !loc && styles.unplaced)}>
        {name}
        <span className={styles.code}>{now}</span>
      </span>
    );
  }
  const old = was.label_code != null && was.row != null ? place(was.label_code, was.row) : t('labels.row.unplaced');
  // A moved row is read once: the screen reader gets the sentence, not the strike, the arrow and the code in pieces.
  return (
    <span className={styles.place}>
      <span className={styles.sr}>{loc?.shelf_name ? t('labels.row.was', { old, now, name: loc.shelf_name }) : t('labels.row.wasBare', { old, now })}</span>
      <span className={styles.visual} aria-hidden>
        <s className={styles.old}>{old}</s>
        <span className={styles.arrow}>
          <Icon name="arrowRight" size={14} />
        </span>
        {name}
        <span className={styles.code}>{now}</span>
      </span>
    </span>
  );
}

function Row({ e, on, leaving, onToggle }: { e: Entry; on: boolean; leaving: boolean; onToggle(): void }) {
  const t = useT();
  const title = entryTitle(e, t);
  const sub =
    e.kind === 'book'
      ? e.book.authors.join(', ')
      : e.kind === 'shelf'
        ? t('labels.row.shelfSub')
        : (e.row.room_name ?? t('labels.row.sub'));
  const number =
    e.kind !== 'book'
      ? ''
      : e.book.progressive_number != null
        ? t('labels.row.number', { n: e.book.progressive_number })
        : t('labels.row.newNumber');
  return (
    // The whole row is the target; the one checkbox inside stays for keyboard and screen readers, and its click bubbles here.
    // eslint-disable-next-line jsx-a11y/click-events-have-key-events, jsx-a11y/no-noninteractive-element-interactions
    <li className={styles.row} data-leaving={leaving ? 'true' : undefined} onClick={onToggle}>
      <Box label={t('labels.row.select', { title })} state={on} />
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
  /** The hint of the one group of a chosen set; «Nell'ordine in cui li hai scelti» when absent. */
  chosenHint?: string;
  /** Keys of the entries that are not ticked. */
  off: ReadonlySet<string>;
  /** Keys of the printed entries that fade out before the list drops them. */
  leaving?: ReadonlySet<string>;
  open: ReadonlySet<GroupId>;
  onToggleEntry(key: string): void;
  onToggleGroup(group: Group): void;
  onToggleOpen(id: GroupId): void;
}

function GroupSection({ group, unitName, chosenHint, off, leaving, open, onToggleEntry, onToggleGroup, onToggleOpen }: QueueListProps & { group: Group }) {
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
        <span className={styles.hint}>{group.id === 'new' && unitName ? t('labels.groups.newHintUnit', { unit: unitName }) : group.id === 'books' && chosenHint ? chosenHint : t(`labels.groups.${group.id}Hint`)}</span>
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
