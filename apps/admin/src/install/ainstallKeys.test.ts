import { describe, expect, it } from 'vitest';
import { LOCALES, t } from '@bookeeper/i18n';
import type { CheckId, StepId } from '../bridge/types';

// The keys built at run time by the wizard: `t()` answers with the key itself when one is missing.
const CHECKS: CheckId[] = ['system', 'arch', 'root', 'docker', 'compose', 'port', 'ports', 'disk', 'sharing', 'existing'];
const STATES = ['ok', 'problem', 'unknown'];
const RUN_STEPS: StepId[] = ['prepare', 'download', 'verify', 'load', 'start', 'certificate', 'health'];
const STEP_NAMES = ['where', 'access', 'checks', 'address', 'install', 'invite', 'sources', 'done', 'found'];
const FIXES = ['downloadDocker', 'installDocker', 'useExternal', 'changePort', 'adopt', 'manual'];

describe('ainstall keys built at run time', () => {
  const keys = [
    ...CHECKS.map((c) => `ainstall.checks.name.${c}`),
    ...CHECKS.flatMap((c) => STATES.map((s) => `ainstall.checks.value.${c}.${s}`)),
    ...RUN_STEPS.map((s) => `ainstall.run.steps.${s}`),
    ...STEP_NAMES.map((s) => `ainstall.stepNames.${s}`),
    ...FIXES.flatMap((f) => [`ainstall.checks.fix.${f}.title`, `ainstall.checks.fix.${f}.text`]),
    ...['local', 'vps'].flatMap((p) => [
      `ainstall.checks.title.${p}`,
      `ainstall.checks.sentence.${p}`,
      `ainstall.address.sentence.${p}`,
      `ainstall.run.title.${p}`,
      `ainstall.run.dir.${p}`,
      `ainstall.connect.where.${p}`,
    ]),
    ...['webpki', 'self', 'none'].flatMap((k) => [`ainstall.done.sentence.${k}`, `ainstall.done.sentenceNoVersion.${k}`]),
    ...['external', 'selfTls', 'none'].map((p) => `ainstall.connect.found.proxy.${p}`),
  ];
  it.each(LOCALES.flatMap((l) => keys.map((k) => [l, k] as const)))('%s has %s', (locale, key) => {
    expect(t(locale, key, { count: 1 })).not.toBe(key);
  });
});
