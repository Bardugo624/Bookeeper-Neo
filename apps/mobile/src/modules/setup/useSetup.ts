import { useCallback, useRef, useState } from 'react';
import { useNavigate } from 'react-router';
import { useT, type Translate } from '../../app/i18n';
import { apiErrorMessage } from '../../kit';
import { usePlatform } from '../../platform';
import { useClient, useSession } from '../../session';

export const AFTER_SETUP = '/search';

// Same limits as the core and `apps/desktop/src/modules/welcome/validate.ts`.
export const NAME_MAX = 80;
export const PASSWORD_MIN = 8;
export const PASSWORD_MAX = 256;

export interface SetupValues {
  libraryName: string;
  displayName: string;
  email: string;
  password: string;
  repeat: string;
}
export type SetupErrors = Partial<Record<keyof SetupValues, string>>;

const length = (v: string) => [...v].length;

/** `K7Q2-••••-••••`: only the first group of the code is shown. */
export function maskCode(code: string): string {
  const head = code.replace(/[^A-Za-z0-9]/g, '').toUpperCase().slice(0, 4);
  return `${head}-••••-••••`;
}

function name(v: string, t: Translate): string | undefined {
  const s = v.trim();
  if (s === '') return t('msetup.errors.required');
  return length(s) > NAME_MAX ? t('msetup.errors.tooLong', { max: NAME_MAX }) : undefined;
}

export function validate(v: SetupValues, t: Translate): SetupErrors {
  const out: SetupErrors = {
    libraryName: name(v.libraryName, t),
    displayName: name(v.displayName, t),
  };
  const email = v.email.trim();
  out.email = email === '' ? t('msetup.errors.required') : email.includes('@') ? undefined : t('msetup.errors.email');
  if (v.password === '') out.password = t('msetup.errors.required');
  else if (length(v.password) < PASSWORD_MIN) out.password = t('msetup.errors.passwordShort', { min: PASSWORD_MIN });
  else if (length(v.password) > PASSWORD_MAX) out.password = t('msetup.errors.tooLong', { max: PASSWORD_MAX });
  if (v.repeat === '') out.repeat = t('msetup.errors.required');
  else if (v.repeat !== v.password) out.repeat = t('msetup.errors.mismatch');
  for (const k of Object.keys(out) as (keyof SetupValues)[]) if (!out[k]) delete out[k];
  return out;
}

/** Creates the first library of the server with the code of the first invitation, then signs in. */
export function useSetup(code: string) {
  const t = useT();
  const client = useClient();
  const platform = usePlatform();
  const signIn = useSession((s) => s.signIn);
  const navigate = useNavigate();
  const running = useRef(false);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [errors, setErrors] = useState<SetupErrors>({});

  const submit = useCallback(
    async (values: SetupValues) => {
      if (running.current) return;
      const found = validate(values, t);
      setErrors(found);
      setError(null);
      if (Object.keys(found).length > 0) return;
      running.current = true;
      setLoading(true);
      try {
        const status = await client.setupStatus();
        if (!status.needs_setup) {
          setError(t('msetup.errors.exists'));
        } else {
          const auth = await client.setup({
            setup_code: code.trim(),
            library_name: values.libraryName.trim(),
            display_name: values.displayName.trim(),
            email: values.email.trim(),
            password: values.password,
            device_name: platform.deviceName(),
            device_kind: 'mobile',
          });
          try {
            await signIn(auth);
          } catch (e) {
            // The device is registered: a hiccup while confirming the session must not keep the page.
            if (useSession.getState().status !== 'ready') throw e;
          }
          navigate(AFTER_SETUP, { replace: true });
          return; // signed in: the page is leaving
        }
      } catch (e) {
        setError(
          apiErrorMessage(t, e, {
            setup_code_invalid: t('msetup.errors.invalid'),
            rate_limited: t('msetup.errors.rateLimited'),
            network: t('msetup.errors.network'),
          }),
        );
      }
      running.current = false;
      setLoading(false);
    },
    [client, code, navigate, platform, signIn, t],
  );

  return { loading, error, errors, submit };
}
