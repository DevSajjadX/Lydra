// What needs the owner now, computed from live state and never from unread notifications.
import { BRANDS, brandsOn, JOB, lastOf, REVIEW, runSentence, troubles, WHO } from "./components/reviewText";
import { setupTitle } from "./components/setupText";
import { claimText, lastRunText, hostKey, hostLabel, newerApi } from "./hub";
import { thisComputer } from "./system";
import { shownName } from "./format";
import { errorText } from "./components/ChannelParts";
import { sameFailure, sameRunFailure, type DismissedJobs } from "./useDismissedJobs";
import type { ChannelResult, ChannelSummary, HubJob, MachinesView, ReviewMode, ReviewRun, ReviewView, SetupView, StatusPayload } from "./types";

export type ItemPlace = "accounts" | "jobs" | "channels" | "machines" | "review" | "settings";

/** Where the settings of a setup request's one group live; Settings for the app's own and for several groups. */
const SETUP_PLACE: Record<string, ItemPlace> = { "Retro": "review", Sync: "accounts", Channels: "channels" };
export type ItemType = "hub" | "approval" | "change" | "job" | "channel" | "machine" | "signin" | "sync" | "file" | "task" | "review" | "setup";

export interface NeedsItem {
  /** `type/hostKey/name`: stable across polls. */
  id: string;
  type: ItemType;
  place: ItemPlace;
  text: string;
  /** The details' title: the problem, without what the details say under it. */
  head: string;
  /** What the details say, where the item knows it better than its type does. */
  body?: string;
  /** The review its button opens, in words. */
  opens?: string;
  /** The failed run of Retro behind it, which Dismiss hides. */
  run?: ReviewRun;
  /** The machine when it is not this Mac, the machine's own name, or an account ID. */
  host: string | null;
  name: string;
}

/** A channel failure the owner must fix. Timeouts and 5xx solve themselves. */
const FIXABLE = /^(no-secret|no-chat|no-url|status:(400|401|403|404))$/;

/** The failed jobs Needs You folds away: all after the first five on screen. */
export const foldedJobs = (items: NeedsItem[]) => items.filter((i) => i.type === "job").slice(5);

/** The newer of the last test and the last delivery. */
export const latest = (c: ChannelSummary): ChannelResult | null =>
  [c.lastTest, c.lastDelivery].reduce<ChannelResult | null>((a, b) => (b && (!a || b.at > a.at) ? b : a), null);

const readable = (state: string) => state === "online" || state === "mismatch";
const newestFirst = <T>(list: T[], at: (x: T) => string) => [...list].sort((a, b) => at(b).localeCompare(at(a)));

export function needsYou(s: {
  status: StatusPayload | null;
  view: MachinesView | null;
  jobs: Record<string, HubJob[]>;
  channels: Record<string, ChannelSummary[]>;
  review?: ReviewView | null;
  setup?: SetupView | null;
  dismissed?: DismissedJobs;
  now?: Date;
}): NeedsItem[] {
  const { status, view, jobs, channels, review, setup, dismissed, now } = s;
  const out: NeedsItem[] = [];
  const add = (type: ItemType, place: ItemPlace, host: string | null, name: string, text: string, head = text) =>
    out.push({ id: `${type}/${hostKey(host)}/${name}`, type, place, host, name, text, head });
  const machines = view?.machines ?? [];
  // Only what can be read now counts: an offline machine solves itself.
  const live = machines.filter((m) => readable(m.state));
  const allJobs = live.flatMap((m) => (jobs[hostKey(m.name)] ?? []).map((j) => ({ host: m.name, j })));
  const on = (host: string | null) => (host === null ? "" : ` on\u00a0${host}`);

  const local = machines.find((m) => m.name === null);
  if (local?.state === "down" && view && ["turnedOff", "notRegistered", "notFound", "translocated"].includes(view.daemon))
    add("hub", "machines", null, "hub", "The background hub isn't running");

  for (const { host, j } of allJobs)
    if (j.job.state === "pending") add("approval", "jobs", host, j.job.name, `${j.job.name} wants to run${on(host)}`);

  const ask = local && readable(local.state) ? setup?.waiting : null;
  if (ask) {
    const who = ask.addedBy && ask.addedBy.app !== "owner" ? claimText(ask.addedBy.appName) : "An agent";
    const title = setupTitle(ask, setup!.fields);
    add("setup", SETUP_PLACE[title] ?? "settings", null, "setup", `${who} asks to set up ${title}`);
  }

  for (const { host, j } of newestFirst(allJobs.filter((x) => x.j.change), (x) => x.j.change!.created))
    add("change", "jobs", host, j.job.name, `${j.job.name}: ${j.change!.addedBy?.appName ?? "An agent"} asks to change it${on(host)}`, `Change to ${j.job.name}`);

  // One item for each brand of Retro with a problem. They also stand for its failed hub job.
  let reviewFailed = false;
  if (review?.state === "on") {
    const stuck = troubles(review);
    const both = !!review.data && brandsOn(review.data.config).length > 1;
    for (const by of BRANDS) {
      const { name, command } = WHO[by];
      const t = stuck.find((x) => x.by === by);
      const newest = (review.data?.config[by].on ?? by === "claude") ? review.data?.runs.find((r) => r.by === by) : undefined;
      const lastFailed = newest?.result === "failed" ? newest : null;
      if (!t && !lastFailed) continue;
      reviewFailed = true;
      if (t?.signedOut) {
        add("review", "review", null, by, `Retro: ${name} is signed out`);
        out[out.length - 1].body = `The ${command} command on ${thisComputer} is signed out. ${WHO[by].signIn}`;
      }
      else if (t) {
        add("review", "review", null, by, `Retro: ${t.problem}`, `Retro can't review ${name} sessions`);
        out[out.length - 1].body = t.problem ?? undefined;
      }
      else if (lastFailed && !sameRunFailure(lastFailed, review.data!.runs, dismissed)) {
        // A dismissed one still stands for its hub job, which would show in its place.
        add("review", "review", null, by, `Retro: ${both ? `${name}'s` : "the"} ${REVIEW[lastFailed.mode].toLowerCase()} failed`);
        out[out.length - 1].body = runSentence(lastFailed);
        out[out.length - 1].run = lastFailed;
        out[out.length - 1].opens = REVIEW[lastFailed.mode].toLowerCase();
      }
    }
  }

  // The next daily review runs a failed one again, so the job's own last exit can be out of date.
  // A failure dismissed as a review stays away as a job too.
  const healed = (x: { host: string | null; j: HubJob }) => {
    const mode = x.host === null && (Object.keys(JOB) as ReviewMode[]).find((m) => JOB[m] === x.j.job.name);
    const runs = review?.data?.runs ?? [];
    const last = mode && lastOf(mode, runs);
    const open = BRANDS.some((by) => {
      const r = runs.find((r) => r.mode === mode && r.by === by);
      return r?.result === "failed" && !sameRunFailure(r, runs, dismissed);
    });
    return !!last && !open && Date.parse(last.startedAt) >= Date.parse(x.j.run.lastRunAt ?? "");
  };
  const failed = allJobs.filter((x) => x.j.job.state === "enabled" && lastRunText(x.j, now)?.failed && !(reviewFailed && x.host === null && Object.values(JOB).includes(x.j.job.name)) && !healed(x)
    && !sameFailure(x.j, dismissed?.[`job/${hostKey(x.host)}/${x.j.job.name}`]));
  for (const { host, j } of newestFirst(failed, (x) => x.j.run.lastRunAt ?? "")) {
    // A rerun sets `lastRunAt` at its start and `lastExit` only at its end, so the pair is not one run.
    const last = j.running ? "is running again" : lastRunText(j, now)!.text.replace(/^Last run failed/, "failed").replace(/^./, (c) => c.toLowerCase());
    add("job", "jobs", host, j.job.name, `${j.job.name} ${last}${on(host)}`, `${j.job.name} ${j.running ? "is running again" : "failed"}`);
  }

  // Channels are read only there: a cached failure elsewhere could never clear.
  const bad = machines.filter((m) => m.state === "online" && m.owner).flatMap((m) =>
    (channels[hostKey(m.name)] ?? []).flatMap((c) => {
      const r = latest(c);
      return r && !r.ok && r.error && FIXABLE.test(r.error) ? [{ host: m.name, c, r }] : [];
    }),
  );
  for (const { host, c, r } of newestFirst(bad, (x) => x.r.at)) {
    // Lowercase after the colon, but not a service's name.
    const why = errorText(r.error, c.kind).replace(/^(?!Telegram)./, (x) => x.toLowerCase());
    add("channel", "channels", host, c.name, `${c.name}: ${why}${on(host)}`, `${c.name}: ${why.replace(/ \(\d+\)$/, "")}`);
  }

  for (const m of machines)
    if (m.state === "pin" || m.state === "refused" || m.state === "mismatch") {
      const why = m.state === "pin" ? "certificate changed" : m.state === "refused" ? "token rejected" : `runs ${newerApi(m) ? "a newer" : "an older"} version`;
      add("machine", "machines", m.name, hostLabel(m.name), `${hostLabel(m.name)}${m.state === "mismatch" ? " " : ": "}${why}`);
    }

  if (status) {
    for (const a of status.accounts)
      if (!a.resolved) add("signin", "accounts", null, a.id, `${shownName(a)} needs a sign-in`);
    if (status.syncActive && status.sync && !status.sync.ok) add("sync", "accounts", null, "sync", status.syncLine);
    if (status.error) add("file", "accounts", null, "accounts.json", status.error);
    // The warnings come as sentences (claude/tasks.rs).
    for (const w of new Set(status.taskWarnings)) add("task", "accounts", null, w, w, w.endsWith("It never runs.") ? "Task never runs" : "Task runs twice");
  }
  return out;
}
