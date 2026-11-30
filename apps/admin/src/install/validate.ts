import type { OwnerForm } from '../bridge/types';
import type { Translate } from '../shell/i18n';

// The limits of the desktop app's welcome form, which are the core's (`api/auth.rs`, `api/setup.rs`).
export const PASSWORD_MIN = 8;
export const PASSWORD_MAX = 256;
export const NAME_MAX = 80;

export type OwnerField = keyof OwnerForm | 'repeat';
export type OwnerErrors = Partial<Record<OwnerField, string>>;

/** Order of the fields in the form: the first with an error takes the focus. */
export const OWNER_FIELDS: OwnerField[] = ['libraryName', 'displayName', 'email', 'password', 'repeat'];

const length = (v: string) => [...v].length;

function nameError(t: Translate, v: string): string | undefined {
  if (v.trim() === '') return t('ainstall.invite.errors.required');
  return length(v.trim()) > NAME_MAX ? t('ainstall.invite.errors.tooLong', { max: NAME_MAX }) : undefined;
}

/** The errors of the owner's form, by field; empty when it can be sent. */
export function ownerErrors(t: Translate, form: OwnerForm, repeat: string): OwnerErrors {
  const out: OwnerErrors = {};
  const set = (key: OwnerField, text: string | undefined) => {
    if (text) out[key] = text;
  };
  set('libraryName', nameError(t, form.libraryName));
  set('displayName', nameError(t, form.displayName));
  const email = form.email.trim();
  set('email', email === '' ? t('ainstall.invite.errors.required') : email.includes('@') ? undefined : t('ainstall.invite.errors.email'));
  if (form.password === '') set('password', t('ainstall.invite.errors.required'));
  else if (length(form.password) < PASSWORD_MIN) set('password', t('ainstall.invite.errors.passwordShort', { min: PASSWORD_MIN }));
  else if (length(form.password) > PASSWORD_MAX) set('password', t('ainstall.invite.errors.tooLong', { max: PASSWORD_MAX }));
  if (!out.password && repeat !== form.password) set('repeat', t('ainstall.invite.errors.mismatch'));
  return out;
}
