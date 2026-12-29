// The Jobs list: hub jobs by state, then launchd jobs, as a grid with one Tab stop.
import { useRef, useState, type MouseEvent, type ReactNode } from "react";
import { claimText, hostKey, hostLabel, jobGroup, lastResultShort, launchdScheduleText, nextRunText, scheduleShort, timeText, type JobGroup } from "../hub";
import type { AdoptedJob, HubJob, Machine } from "../types";
import type { HubData } from "../useHub";
import { HostProblems, OfflineLines, FilterChip, hostsOf, unreachable, type HostFilter } from "./HubViews";
import { AsksIcon, ChevronRightIcon, ClockIcon, FailedIcon, MoreIcon, NotRunIcon, OkIcon, PausedIcon, RunningIcon, StoppedIcon } from "./icons";
import { Mark, type Tone } from "./Marks";
import Menu, { MenuItem } from "./Menu";
import type { DecisionKind, Owned } from "./NeedsDetails";
import { useRowSlides } from "./motion";
import { useRoving } from "./useRoving";
import { useStill } from "./useSettled";
import { Callout, Loading } from "./Views";

export type Group = JobGroup | "launchd";
/** `id` is the row ID: `job/<hostKey>/<name>` or `launchd/<label>`. */
export type JobRow = { id: string; group: Group } & ({ m: Machine; j: HubJob; a?: undefined } | { a: AdoptedJob; m?: undefined; j?: undefined });

const GROUPS: [Group, string][] = [["pending", "Needs approval"], ["running", "Running"], ["scheduled", "Scheduled"], ["off", "Disabled"], ["launchd", "launchd"]];

/** The rows a filter shows, in the order of the list. */
export function jobRows(d: HubData, filter: HostFilter): JobRow[] {
  const hub: JobRow[] = hostsOf(d, filter).flatMap((m) =>
    (d.jobs[hostKey(m.name)] ?? []).map((j) => ({ id: `job/${hostKey(m.name)}/${j.job.name}`, group: jobGroup(j), m, j })));
  const adopted: JobRow[] = filter === undefined || filter === null
    ? (d.adopted?.items ?? []).map((a) => ({ id: `launchd/${a.label}`, group: "launchd", a })) : [];
  return GROUPS.flatMap(([g]) => [...hub, ...adopted].filter((r) => r.group === g));
}

/** An unreachable machine already has its own line (HostProblems, OfflineLines). */
export function jobReadErrors(d: HubData, filter: HostFilter): string[] {
  const errors = hostsOf(d, filter).flatMap((m) => {
    const e = d.jobErrors[hostKey(m.name)];
    return e && !unreachable(m) ? [`Could not read jobs on ${hostLabel(m.name)}: ${e}`] : [];
  });
  if (d.adoptedError && !filter) errors.push(`Could not read launchd jobs: ${d.adoptedError}`);
  return errors;
}

export const rowName = (id: string) => id.slice(id.indexOf("/", id.startsWith("job/") ? 4 : 0) + 1);

/** Where a decision is kept: approve, change and run share their ID with the Needs You item. */
const TYPE: Partial<Record<DecisionKind, string>> = { approve: "approval", approveChange: "change", dismiss: "change", run: "job" };
export const jobTarget = (kind: DecisionKind, host: string | null, name: string) => {
  const type = TYPE[kind] ?? "act";
  return { id: `${type}/${hostKey(host)}/${name}`, type, host, name };
};
export const launchdTarget = (label: string) => ({ id: `launchd/${label}`, type: "launchd", host: null, name: label });

/** What kind of thing a decision ID is about. A job named "sync" or "hub" is not the sync or the hub. */
export const subjectOf = (id: string) => {
  const type = id.split("/")[0];
  return ["approval", "change", "job", "act"].includes(type) ? "job" : type;
};

/** The decisions about one hub job. */
export const jobDecs = <T extends Owned>(decs: Record<string, T>, host: string | null, name: string): T[] =>
  Object.entries(decs).filter(([id, d]) => subjectOf(id) === "job" && d.host === host && d.name === name).map(([, d]) => d);

/** The decisions about one row. */
export const decsOf = (decs: Record<string, Owned>, r: JobRow) => (r.a ? (decs[r.id] ? [decs[r.id]] : []) : jobDecs(decs, r.m.name, r.j.job.name));

/** Stop on a running row. A row that moved puts it where something else was: a press is ignored for a moment. */
function StopButton({ busy, name, onPress }: { busy: boolean; name: string; onPress: () => void }) {
  const [ref, settled] = useStill();
  return (
    <button ref={ref} type="button" className="btn" tabIndex={-1} aria-disabled={busy || undefined} data-busy={busy || undefined} aria-label={`${busy ? "Stopping…" : "Stop"}, ${name}`}
      onClick={(e: MouseEvent<HTMLButtonElement>) => {
        e.stopPropagation();
        if (!settled(e) || busy) return;
        // The button leaves with the run: a key press keeps the focus on its row.
        if (e.detail === 0) e.currentTarget.closest<HTMLElement>("[data-row]")?.focus();
        onPress();
      }}>{busy ? "Stopping…" : "Stop"}</button>
  );
}

/** What failed, as "{job}: could not approve. {reason}". */
export const VERB: Record<DecisionKind, string> = { approve: "approve", approveChange: "approve the change", dismiss: "dismiss the change", run: "run", stop: "stop", enable: "enable", disable: "disable", remove: "remove", start: "start", sync: "sync", approveSetup: "approve", dismissSetup: "dismiss the request", dismissJob: "dismiss the failure" };

/** A job's state: its color and its icon. The row and the details say it in words. */
export type Look = "asks" | "running" | "off" | "failed" | "ok" | "stopped" | "never" | "unloaded";
const LOOK: Record<Look, [Tone, ReactNode]> = {
  asks: ["amber", <AsksIcon />],
  running: ["blue", <RunningIcon />],
  off: ["dim", <PausedIcon />],
  failed: ["red", <FailedIcon />],
  ok: ["green", <OkIcon />],
  stopped: ["amber", <StoppedIcon />],
  never: ["dim", <NotRunIcon />],
  unloaded: ["amber", <AsksIcon />],
};
export const When = ({ text }: { text: string }) => <Mark tone="violet" icon={<ClockIcon />}>{text}</Mark>;

/** A shell script that SIGINT or SIGTERM ended, also by Stop, exits with 130 or 143. */
const adoptedLook = (exit: number): Look => (exit === 0 ? "ok" : exit === 130 || exit === 143 ? "stopped" : "failed");
const RESULT = { ok: "ok", failed: "failed", other: "stopped" } as const;
function lookOf(r: JobRow): Look {
  if (r.a) {
    const a = r.a;
    if (a.error) return "failed";
    if (!a.loaded) return "unloaded";
    if (a.pid != null) return "running";
    // launchd gives no exit code for a job that never ran or that a signal ended.
    return a.lastExit == null ? "never" : adoptedLook(a.lastExit);
  }
  if (r.group === "pending") return "asks";
  if (r.group === "running") return "running";
  if (r.group === "off") return "off";
  const result = lastResultShort(r.j);
  return result ? RESULT[result.state] : "never";
}
export const StateMark = ({ look, children }: { look: Look; children: ReactNode }) => <Mark tone={LOOK[look][0]} icon={LOOK[look][1]}>{children}</Mark>;

/** The last run. A list row has the state's icon at its start, so its words have none. */
export function ResultMark({ r, inRow = false }: { r: JobRow; inRow?: boolean }) {
  const mark = (look: Look, text: string) => (inRow ? <Mark tone={LOOK[look][0]}>{text}</Mark> : <StateMark look={look}>{`Last run ${text}`}</StateMark>);
  if (r.a) {
    if (r.a.lastExit == null) return null;
    const look = adoptedLook(r.a.lastExit);
    // launchd gives no time.
    return mark(look, `${inRow ? "last run " : ""}${look}${look === "ok" ? "" : ` (exit\u00a0${r.a.lastExit})`}`);
  }
  const result = lastResultShort(r.j);
  return result ? mark(RESULT[result.state], result.text) : inRow ? mark("never", "not run yet") : <StateMark look="never">Not run yet</StateMark>;
}

/** Name, state, the second line and the next run of a row. */
function texts(r: JobRow, machine: string | null): { name: string; look: Look; sub: ReactNode[]; next: string } {
  const last = <ResultMark r={r} inRow />;
  if (r.a) {
    const a = r.a;
    const state = a.error ? <Mark tone="red">Could not read</Mark> : !a.loaded ? <Mark tone="amber">Not loaded</Mark> : a.pid != null ? <Mark tone="blue">Running</Mark> : a.lastExit == null && "Not running";
    return { name: claimText(a.label), look: lookOf(r), sub: [a.schedule && <When text={launchdScheduleText(a.schedule)} />, state, !a.error && a.lastExit != null && last], next: "" };
  }
  const { j } = r;
  const change = j.change && <StateMark look="asks">Change waiting</StateMark>;
  const who = j.job.addedBy?.appName;
  const sub = r.group === "pending" ? [<Mark tone="amber">Needs approval</Mark>, who ? `Added by ${claimText(who)}` : "Added by an agent"]
    : r.group === "running" ? [<Mark tone="blue">{j.run.lastRunAt ? `Running since ${timeText(j.run.lastRunAt)}` : "Running"}</Mark>, change]
    : r.group === "off" ? [<Mark tone="dim">Disabled</Mark>, change || last]
    : [change, <When text={scheduleShort(j.job.schedule)} />, last];
  return { name: j.job.name, look: lookOf(r), sub: [...sub, machine], next: r.group === "scheduled" && j.run.nextRunAt ? nextRunText(j.run.nextRunAt) : "" };
}

interface ListProps {
  d: HubData;
  filter: HostFilter;
  selected: string | null;
  decs: Record<string, Owned & { error?: string }>;
  /** The row whose details show: they announce its errors. */
  shown: string | null;
  onSelect: (id: string) => void;
  onShow: (id: string, focus: boolean) => void;
  onStop: (r: JobRow) => void;
  onHost: (h: HostFilter) => void;
  onRetry: () => void;
  onOpenMachines: (host?: string | null) => void;
}

export function Jobs({ d, filter, selected, decs, shown, onSelect, onShow, onStop, onHost, onRetry, onOpenMachines }: ListProps) {
  const roving = useRoving<HTMLDivElement>();
  const rows = jobRows(d, filter);
  const hosts = hostsOf(d, filter);
  const several = (d.view?.machines.length ?? 0) > 1 && filter === undefined;
  const read = !!d.view && hosts.every((m) => (m.state !== "checking" && unreachable(m)) || !!d.jobs[hostKey(m.name)] || !!d.jobErrors[hostKey(m.name)]);
  const keys = rows.map((r) => `${r.id} ${r.group}${r.j?.change ? " change" : ""}`);
  useRowSlides(roving.ref, keys.join("\n"), read, String(filter));
  // With rows on screen the footer says all of this (App), so no row moves.
  const quiet = rows.length > 0;
  const errors = quiet ? [] : jobReadErrors(d, filter);
  return (
    <>
      {filter !== undefined && <div className="chips"><FilterChip text={hostLabel(filter)} onRemove={() => onHost(undefined)} /></div>}
      {!quiet && <HostProblems d={d} filter={filter} onOpenMachines={onOpenMachines} />}
      {errors.map((e) => <Callout key={e} hot acts={<button type="button" className="btn" onClick={onRetry}>Try again</button>}>{e}</Callout>)}
      {!read && rows.length === 0 && !d.error && <Loading label="Loading jobs" rows={4} />}
      {read && rows.length === 0 && filter !== undefined && (
        <div className="empty-state">
          <p className="title" tabIndex={-1}>No jobs on {hostLabel(filter)}</p>
          <button type="button" className="btn" onClick={() => onHost(undefined)}>Show all machines</button>
        </div>
      )}
      <div role={quiet ? "grid" : undefined} className="needs-grid" aria-label={quiet ? "Jobs" : undefined} ref={roving.ref} onFocus={roving.onFocus} onKeyDown={roving.onGridKeyDown}>
        {rows.flatMap((r, i) => {
          const t = texts(r, several && r.m ? r.m.name : null);
          const on = selected === r.id;
          const mine = decsOf(decs, r);
          const failed = mine.find((x) => x.error);
          const stopping = mine.some((x) => x.kind === "stop" && x.state === "busy");
          const running = r.a ? r.a.pid != null : r.j.running;
          const away = !!r.m && (unreachable(r.m) || r.m.state === "mismatch");
          const row = (
            <div key={r.id} role="row" className="lrow need job" data-row data-row-id={r.id} data-slide={r.id} tabIndex={-1}
              aria-selected={on} aria-current={on || undefined}
              onFocus={(e) => e.target === e.currentTarget && onSelect(r.id)}
              onClick={() => onShow(r.id, false)}
              onKeyDown={(e) => { if (e.key === "Enter" && e.target === e.currentTarget) { e.preventDefault(); onShow(r.id, true); } }}>
              <span role="gridcell" className="need-cell">
                <span className={`state-ico t-${LOOK[t.look][0]}`} aria-hidden="true">{LOOK[t.look][1]}</span>
                <span className="lrow-main">
                  <span className="job-top"><b>{t.name}</b>{t.next && <span className="job-next"><span className="sr-only">Next run </span>{t.next}</span>}</span>
                  <span className="marks">{t.sub.filter(Boolean).map((p, k) => <span key={k}>{p}</span>)}</span>
                  {failed && (
                    <span className="lrow-sub hot-text" role={shown === r.id ? undefined : "alert"}>Could not {VERB[failed.kind]}{shown !== r.id && `. ${failed.why}`}</span>
                  )}
                </span>
              </span>
              {running && !away ? (
                <span role="gridcell"><StopButton busy={stopping} name={t.name} onPress={() => onStop(r)} /></span>
              ) : (
                <span className="need-go" aria-hidden="true"><ChevronRightIcon /></span>
              )}
            </div>
          );
          if (rows[i - 1]?.group === r.group) return [row];
          const title = GROUPS.find(([g]) => g === r.group)![1];
          return [<div key={r.group} role="row" data-slide={r.group}><div role="gridcell"><h2 className="group-h">{title}</h2></div></div>, row];
        })}
      </div>
      {!quiet && <OfflineLines d={d} filter={filter} />}
    </>
  );
}

/** The toolbar's ⋯: the machine filter and the launchd sheet. */
export function JobsTools({ machines, host, onHost, onChoose }: { machines: Machine[]; host: HostFilter; onHost: (h: HostFilter) => void; /** Absent where only the machine filter applies. */ onChoose?: () => void }) {
  const [open, setOpen] = useState(false);
  const btn = useRef<HTMLButtonElement>(null);
  const close = (refocus: boolean) => {
    setOpen(false);
    if (refocus) btn.current?.focus();
  };
  const item = (text: string, act: () => void, checked?: boolean) => <MenuItem key={text} text={text} checked={checked} onPick={() => { close(true); act(); }} />;
  return (
    <>
      <button ref={btn} type="button" className="icon-btn" data-jobs-menu aria-label="More actions" title="More actions" aria-haspopup="menu" aria-expanded={open} onClick={() => setOpen(!open)}>
        <MoreIcon />
      </button>
      {open && (
        <Menu anchor={btn} onClose={close} label="More actions" className="more-menu">
          {machines.length > 1 && (
            <>
              {item("All machines", () => onHost(undefined), host === undefined)}
              {machines.map((m) => item(hostLabel(m.name), () => onHost(m.name), host === m.name))}
              {onChoose && <div className="mm-sep" role="separator" />}
            </>
          )}
          {onChoose && item("Choose launchd jobs…", onChoose)}
        </Menu>
      )}
    </>
  );
}
