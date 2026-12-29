// Failed jobs and Retro reviews the owner already knows about: out of Needs You until it works again or fails in another way.
import { useCallback, useEffect, useState } from "react";
import { hostKey, lastRunText } from "./hub";
import type { HubJob, ReviewRun } from "./types";
import type { HubData } from "./useHub";

const KEY = "lydra.dismissedJobs";

/** By `NeedsItem.id`, or `reviewKey`: how it failed, and the run it was dismissed at. */
export type DismissedJobs = Record<string, { exit: string; at: string }>;

/** The same failure goes on: no run worked since, and the last one did not fail in another way. */
export function sameFailure(j: HubJob, was: DismissedJobs[string] | undefined): boolean {
  if (!was || j.run.lastExit === "0") return false;
  if (lastRunText(j)?.failed && j.run.lastExit !== was.exit) return false;
  // An older hub on another machine sends no `lastOkAt`: only its last day is known.
  const ok = j.run.lastOkAt ?? j.run.recent?.filter((r) => r.exit === "0").at(-1)?.at;
  return !ok || ok <= was.at;
}

/** A dismissed review: one for each brand and mode, so a daily failure never takes the place of a weekly one. */
export const reviewKey = (r: ReviewRun) => `review/./${r.by}/${r.mode}`;

/** The same for a failed run of Retro. `runs`: every run, the newest first. */
export function sameRunFailure(r: ReviewRun, runs: ReviewRun[], all: DismissedJobs | undefined): boolean {
  const was = all?.[reviewKey(r)];
  return !!was && r.result === "failed" && (r.error ?? "") === was.exit
    && !runs.some((x) => x.by === r.by && x.mode === r.mode && !["failed", "stopped", "skipped"].includes(x.result) && Date.parse(x.startedAt) > Date.parse(was.at));
}

function read(): DismissedJobs {
  try {
    return JSON.parse(localStorage.getItem(KEY) ?? "{}") ?? {};
  } catch {
    return {};
  }
}

export function useDismissedJobs(hub: HubData) {
  const [dismissed, setDismissed] = useState(read);
  useEffect(() => localStorage.setItem(KEY, JSON.stringify(dismissed)), [dismissed]);
  // Forgotten once over, so the next failure shows. A machine that cannot be read says nothing.
  const over = Object.keys(dismissed).filter((id) => {
    const m = hub.view?.machines.find((x) => id.startsWith(`job/${hostKey(x.name)}/`));
    const jobs = m && (m.state === "online" || m.state === "mismatch") ? hub.jobs[hostKey(m.name)] : undefined;
    const j = jobs?.find((x) => id === `job/${hostKey(m!.name)}/${x.job.name}`);
    return !!jobs && (!j || !sameFailure(j, dismissed[id]));
  }).join("\n");
  const restore = useCallback((ids: string[]) => setDismissed((all) => Object.fromEntries(Object.entries(all).filter(([id]) => !ids.includes(id)))), []);
  useEffect(() => {
    if (over) restore(over.split("\n"));
  }, [over, restore]);
  const dismissJob = useCallback((id: string, j: HubJob) => setDismissed((all) => ({ ...all, [id]: { exit: j.run.lastExit ?? "", at: j.run.lastRunAt ?? "" } })), []);
  const dismissRun = useCallback((r: ReviewRun) => setDismissed((all) => ({ ...all, [reviewKey(r)]: { exit: r.error ?? "", at: r.startedAt } })), []);
  return { dismissed, dismissJob, dismissRun, restore };
}
