import { useEffect, useRef, type ReactNode } from 'react';
import { Button, Icon, Spinner, type IconName } from '@bookeeper/ui/base';
import { useT } from '../shell/i18n';
import styles from './install.module.css';

export interface FooterProps {
  /** «Indietro»; absent where the way is only forward. */
  onBack?: (() => void) | undefined;
  /** The main action, on the right. */
  primary?: ReactNode;
  /** A quiet line before it. */
  note?: ReactNode;
}

export interface FrameProps extends FooterProps {
  title: string;
  sentence?: string;
  children?: ReactNode;
  /** The width of the content: 620 (default), 660 or 816 px, as the sketches have it. */
  size?: 'md' | 'lg' | 'xl';
}

/** The panel of a step: title (Lora 24), the sentence, the content, and the foot with «Indietro» and the main action. */
export function Frame({ title, sentence, children, size = 'md', onBack, primary, note }: FrameProps) {
  const t = useT();
  const heading = useRef<HTMLHeadingElement>(null);
  // The panel changes with the step: the title takes the focus, for screen readers.
  useEffect(() => heading.current?.focus({ preventScroll: true }), []);
  return (
    <section className={styles.panel} aria-labelledby="install-title">
      <div className={styles.body}>
        <h2 id="install-title" ref={heading} tabIndex={-1} className={styles.title}>
          {title}
        </h2>
        {sentence ? <p className={styles.sentence}>{sentence}</p> : null}
        <div className={`${styles.content} ${styles[size]}`}>{children}</div>
      </div>
      <footer className={styles.foot}>
        <div>
          {onBack ? (
            <Button variant="ghost" onClick={onBack}>
              {t('admin.common.back')}
            </Button>
          ) : null}
        </div>
        <div className={styles.footRight}>
          {note ? <span className={styles.footNote}>{note}</span> : null}
          {primary}
        </div>
      </footer>
    </section>
  );
}

export interface ChoiceProps {
  name: string;
  checked: boolean;
  onSelect: () => void;
  title: string;
  description: string;
  tag?: ReactNode;
  disabled?: boolean;
  /** Shown inside the card while it is chosen. */
  children?: ReactNode;
}

/** A card that is a radio button: the whole head chooses; what it needs shows inside once chosen. */
export function Choice({ name, checked, onSelect, title, description, tag, disabled, children }: ChoiceProps) {
  return (
    <div className={styles.card} data-checked={checked} data-disabled={disabled ? 'true' : undefined}>
      <label className={styles.cardHead}>
        <input type="radio" className={styles.radio} name={name} checked={checked} disabled={disabled} onChange={onSelect} />
        <span className={styles.dot} aria-hidden="true" />
        <span className={styles.cardText}>
          <span className={styles.cardTitle}>
            {title}
            {tag}
          </span>
          <span className={styles.cardDesc}>{description}</span>
        </span>
      </label>
      {checked && children ? <div className={styles.cardBody}>{children}</div> : null}
    </div>
  );
}

/** A line with a tick (ok), a warning (warn) or neither (quiet). */
export function Verdict({ tone, children }: { tone: 'ok' | 'warn' | 'quiet'; children: ReactNode }) {
  const icon: IconName | null = tone === 'ok' ? 'check' : tone === 'warn' ? 'alert' : null;
  return (
    <p className={styles.verdict} data-tone={tone}>
      {icon ? (
        <span className={styles.verdictIcon}>
          <Icon name={icon} size={14} />
        </span>
      ) : null}
      <span>{children}</span>
    </p>
  );
}

/** The amber box of a problem: its title, its sentence and its actions. */
export function ProblemBox({ title, text, children }: { title: string; text: string; children?: ReactNode }) {
  return (
    <div className={styles.problem} role="group" aria-label={title}>
      <p className={styles.problemTitle}>{title}</p>
      <p className={styles.problemText}>{text}</p>
      {children ? <div className={styles.actions}>{children}</div> : null}
    </div>
  );
}

export function Loading({ label }: { label: string }) {
  return (
    <div className={styles.loading}>
      <Spinner label={label} size={20} />
    </div>
  );
}

/** «Dettagli tecnici» opens by itself where the sketch shows the lines. */
export function useOpenOnMount(enabled: boolean) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!enabled) return;
    const toggle = ref.current?.querySelector<HTMLButtonElement>('button[aria-expanded="false"]');
    toggle?.click();
  }, [enabled]);
  return ref;
}

/** The page's own title is for screen readers: the sketches show the step's title, which is the `h2` under it. */
export function Page({ title, children }: { title: string; children: ReactNode }) {
  return (
    <>
      <h1 className={styles.srOnly}>{title}</h1>
      {children}
    </>
  );
}
