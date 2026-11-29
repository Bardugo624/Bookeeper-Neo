import { useState } from 'react';
import type { Metadata } from '@bookeeper/api';
import { Icon } from '@bookeeper/ui/base';
import { useT } from '../../app';
import { MAX_TAGS_PER_BOOK, useTags, useTagWrites } from '../tags';
import styles from './BookForm.module.css';

/** Same comparison as the core: outer spaces and letter case do not count. */
const sameName = (a: string, b: string): boolean => a.trim().toLowerCase() === b.trim().toLowerCase();

/** Longest tag name of the core, and the color a new tag gets. */
const NAME_MAX = 40;
const NEW_TAG_COLOR = 'sage';

/** Most subjects offered. */
export const MAX_SUGGESTED = 5;

export interface SuggestedTagsProps {
  metadata: Metadata | null | undefined;
  /** Ids of the tags chosen for the book. */
  tagIds: string[];
  onChange(ids: string[]): void;
  disabled?: boolean;
}

/** The subjects the sources gave, as tags to press: one becomes a tag of the book and leaves the list. */
export function SuggestedTags({ metadata, tagIds, onChange, disabled }: SuggestedTagsProps) {
  const t = useT();
  const tags = useTags();
  const { create } = useTagWrites();
  const [busy, setBusy] = useState(false);
  const all = tags.data ?? [];
  const chosen = all.filter((tag) => tagIds.includes(tag.id));
  const names: string[] = [];
  for (const s of metadata?.subjects ?? []) {
    const name = s.trim();
    if (name === '' || name.length > NAME_MAX || names.some((n) => sameName(n, name))) continue;
    names.push(name);
  }
  const shown = names.slice(0, MAX_SUGGESTED).filter((name) => !chosen.some((tag) => sameName(tag.name, name)));
  if (shown.length === 0) return null;
  const full = tagIds.length >= MAX_TAGS_PER_BOOK;

  const press = async (name: string) => {
    if (busy) return;
    const existing = all.find((tag) => sameName(tag.name, name));
    if (existing) return onChange([...tagIds, existing.id]);
    setBusy(true);
    try {
      const made = await create.mutateAsync({ name, color: NEW_TAG_COLOR });
      onChange([...tagIds, made.id]);
    } catch {
      // The tag may exist already (made elsewhere): the list refreshes and the next press finds it.
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className={styles.suggested} role="group" aria-label={t('books.lookup.choices.suggestedTags')}>
      <span className={styles.suggestedLabel}>{t('books.lookup.choices.suggestedTags')}</span>
      {shown.map((name) => (
        <button
          key={name}
          type="button"
          className={styles.suggestedButton}
          disabled={disabled || busy || full || tags.isPending}
          onClick={() => void press(name)}
        >
          <Icon name="plus" size={12} />
          <span className={styles.suggestedName}>{name}</span>
        </button>
      ))}
    </div>
  );
}
