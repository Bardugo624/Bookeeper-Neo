import type { OpOutcome, ProgressEvent, StepId } from '../bridge/types';
import type { StepItem, StepState } from '../kit';

/** The items of a `StepList` for `ids`, from the last event of each step; `failed` marks the step an outcome says failed. */
export function liveItems(
  ids: StepId[],
  events: ProgressEvent[],
  failed: StepId | null,
  doneBefore: ReadonlySet<StepId>,
  describe: (id: StepId, event: ProgressEvent | undefined) => { label: string; detail?: string },
): StepItem[] {
  return ids.map((id) => {
    const event = events.find((e) => e.step === id);
    const state: StepState = failed === id ? 'failed' : (event?.state ?? (doneBefore.has(id) ? 'done' : 'pending'));
    const { label, detail } = describe(id, event);
    const item: StepItem = { id, label, state };
    if (detail) item.detail = detail;
    if (state === 'running' && event?.fraction != null) item.fraction = event.fraction;
    return item;
  });
}

export function failedStep(outcome: OpOutcome | null): StepId | null {
  return outcome && !outcome.ok ? outcome.step : null;
}
