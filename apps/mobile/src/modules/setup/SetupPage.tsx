import { useId, useState, type FormEvent } from 'react';
import { Button, Field, Input } from '@bookeeper/ui/base';
import { useT } from '../../app/i18n';
import { Screen } from '../../kit';
import { maskCode, useSetup, type SetupValues } from './useSetup';
import styles from './Setup.module.css';

const EMPTY: SetupValues = { libraryName: '', displayName: '', email: '', password: '', repeat: '' };

/** The form that creates the first library; the code comes from the link and is only shown masked. */
export function SetupPage({ code }: { code: string }) {
  const t = useT();
  const formId = useId();
  const [values, setValues] = useState(EMPTY);
  const { loading, error, errors, submit } = useSetup(code);

  const onSubmit = (e: FormEvent) => {
    e.preventDefault();
    void submit(values);
  };
  const field = (
    key: keyof SetupValues,
    label: string,
    extra: { type?: string; autoComplete?: string } = {},
  ) => (
    <Field label={label}>
      <Input
        className={styles.input}
        name={key}
        type={extra.type ?? 'text'}
        value={values[key]}
        autoComplete={extra.autoComplete ?? 'off'}
        spellCheck={false}
        enterKeyHint="next"
        aria-invalid={errors[key] ? true : undefined}
        onChange={(e) => setValues((s) => ({ ...s, [key]: e.target.value }))}
      />
      {errors[key] ? (
        <p className={styles.error} role="alert">
          {errors[key]}
        </p>
      ) : null}
    </Field>
  );

  return (
    <Screen
      title={t('msetup.title')}
      footer={
        <div className={styles.actions}>
          <Button type="submit" form={formId} variant="primary" loading={loading} loadingLabel={t('msetup.busy')}>
            {t('msetup.action')}
          </Button>
        </div>
      }
    >
      <form id={formId} className={styles.content} onSubmit={onSubmit} noValidate>
        <p className={styles.lead}>{t('msetup.lead')}</p>
        <p className={styles.code}>
          <span>{t('msetup.code')}</span>
          <strong>{maskCode(code)}</strong>
        </p>
        {field('libraryName', t('msetup.fields.libraryName'))}
        {field('displayName', t('msetup.fields.displayName'), { autoComplete: 'name' })}
        {field('email', t('msetup.fields.email'), { type: 'email', autoComplete: 'email' })}
        {field('password', t('msetup.fields.password'), { type: 'password', autoComplete: 'new-password' })}
        {field('repeat', t('msetup.fields.repeat'), { type: 'password', autoComplete: 'new-password' })}
        {error ? (
          <p className={styles.error} role="alert">
            {error}
          </p>
        ) : null}
      </form>
    </Screen>
  );
}
