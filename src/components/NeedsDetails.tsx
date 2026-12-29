// The details of one Needs You item: what there is to know, and the pinned action.
import { Fragment, useState, type ReactNode } from "react";
import * as api from "../api";
import { claimText, cmdText, hostKey, hostLabel, lastRunText, machineLine, timeText } from "../hub";
import { shownName } from "../format";
import { latest, type NeedsItem } from "../needsYou";
import { MAC } from "../system";
import type { AccountStatus, HubJob, LogTimeFormat, Machine, ReviewRun, SetupAsk, SetupField, SetupValue, SetupView, StatusPayload } from "../types";
import type { HubData } from "../useHub";
import { OpenButton, SAME_LOGIN_NOTE, SIGN_IN_NOTE } from "./Accounts";
import { failOf } from "./ChannelParts";
import { ownerBlock } from "./HubViews";
import { Command, Fact, PlaceLink } from "./Facts";
import { ApprovalBody, ChangeBody, Changed, RunOutput, Since, Stale, diffOf, reviewed, useReviewed } from "./JobDecision";
import type { RowAct } from "./NeedsYou";
import { placeLabel } from "./Frame";
import { ArrowRightIcon } from "./icons";
import { WillShare } from "./MoveTo";
import { askSince, context, fits, listDiff, shares, valueText, type Read, type Share } from "./setupText";
import { CmdText } from "./CmdText";
import { Folder } from "./Sessions";
import { BRANDS, count, WHO } from "./reviewText";
import { Pane } from "./TwoPane";

/** The details' heading. A sentence that can run long stays in the body. */
export const headOf = (i: NeedsItem): string => (i.type === "file" ? "Accounts file" : i.type === "sync" ? i.text.split(" at ")[0] : i.head);

export interface DetailProps {
  item: NeedsItem;
  d: HubData;
  status: StatusPayload | null;
  fmt: LogTimeFormat;
  /** Start, Open Login Items, Run again or Sync now: the row's button too. */
  act: RowAct | null;
  /** The owner's action on this item: what runs, or why it failed. App holds it. */
  dec?: Decision;
  opening: ReadonlySet<string>;
  openErrors: Record<string, string>;
  otherRunning: (id: string) => boolean;
  onOpen: (id: string) => void;
  /** Goes to the item in its place. */
  onShow: () => void;
  onMachines: () => void;
  onDismissJob: (j: HubJob) => void;
  onDismissRun: (r: ReviewRun) => void;
  onDecide: (kind: DecisionKind, run: () => Promise<unknown>) => void;
  /** This item took the place of one just decided (`Pane`). */
  arming?: boolean;
}

export type DecisionKind = "approve" | "approveChange" | "dismiss" | "run" | "stop" | "enable" | "disable" | "remove" | "start" | "sync" | "approveSetup" | "dismissSetup" | "dismissJob";
export interface Decision {
  kind: DecisionKind;
  state: "busy" | "done" | "failed";
  error?: string;
  /** The reason alone, for a row that already names what failed. */
  why?: string;
}
/** A decision with what it is about. `from`: the run before the press. */
export interface Owned extends Decision {
  host: string | null;
  name: string;
  from?: string | null;
}

/** `busy` keeps the focus on a button that cannot act for now. */
const primary = (label: string, onClick: () => void, off = false, busy = false) => (
  <button type="button" className="btn primary" disabled={off} aria-disabled={busy || undefined} data-busy={(busy && (label.endsWith("…") || label === "Running")) || undefined} onClick={() => { if (!busy) onClick(); }}>{label}</button>
);

/** The item's late messages, above the pinned bar. Null when there is none. */
function noteOf(error: string | undefined, r?: ReturnType<typeof useReviewed>) {
  const since = r?.since ?? [];
  if (!error && !r?.stale && !since.length) return null;
  return (
    <>
      {r?.stale && <Stale onShow={showNew(r.renew)} />}
      {since.length > 0 && <Changed key={reviewed(r!.shown)} lines={since} />}
      {error && <p className="hot-text" role="alert">{error}</p>}
    </>
  );
}

/** Takes the new version; the button leaves, so the focus goes to the details. */
const showNew = (renew: () => void) => (button: HTMLElement) => {
  button.closest(".pane-details")?.querySelector<HTMLElement>(".pane-scroll")?.focus();
  renew();
};

const ShowIn = ({ item, onShow }: { item: NeedsItem; onShow: () => void }) => <PlaceLink onClick={onShow}>Show in {placeLabel(item.place)}</PlaceLink>;

type JobProps = DetailProps & { m: Machine; j: HubJob };

/** Why this Mac cannot decide there, and whether adding the machine again helps. */
const blockOf = (m: Machine) => {
  const text = ownerBlock(m);
  return text ? { text, machines: m.state === "online" && !m.owner } : null;
};

/** A decision that runs, or ended and waits for its read: the buttons stay busy. */
const running = (dec?: Decision) => (dec && dec.state !== "failed" ? dec.kind : null);

function Approval({ item, m, j, dec, arming, onShow, onMachines, onDecide }: JobProps) {
  const r = useReviewed(j);
  const spec = r.shown.job;
  const block = blockOf(m);
  const busy = !!running(dec);
  const approve = () => onDecide("approve", () => api.hubJobAct(m.name, spec.name, "approve", r.shown.specHash));
  return (
    <Pane arm={r.shown.specHash ?? ""} version={reviewed(r.shown)} arming={arming} note={noteOf(dec?.error, r)}
      action={block?.machines ? primary("Open machine", onMachines) : primary(busy ? "Approving…" : "Approve and enable", approve, !!block, busy || r.stale)}>
      <div className="details">
        {block && <p className="warn-text">{block.text}</p>}
        {r.since.length > 0 && <Since key={reviewed(r.shown)} lines={r.since} />}
        <ApprovalBody m={m} spec={spec} />
        <p className="dim">Don't recognize it? Remove the job in Jobs.</p>
        <ShowIn item={item} onShow={onShow} />
      </div>
    </Pane>
  );
}

function Change({ item, m, j, dec, arming, onShow, onMachines, onDecide }: JobProps) {
  const r = useReviewed(j);
  const block = blockOf(m);
  const c = r.shown.change!;
  const lines = diffOf(r.shown.job, c.job);
  const busy = running(dec);
  const act = (a: "approve" | "dismiss") => onDecide(a === "approve" ? "approveChange" : "dismiss", () => api.hubChangeAct(m.name, r.shown.job.name, a, c.hash));
  const dismiss = (
    <button type="button" className={`btn ${lines.length ? "aside" : "primary"}`} disabled={!!block} aria-disabled={!!busy || r.stale || undefined} data-busy={busy === "dismiss" || undefined}
      onClick={() => { if (!busy && !r.stale) act("dismiss"); }}>
      {busy === "dismiss" ? "Dismissing…" : "Dismiss"}
    </button>
  );
  return (
    <Pane arm={`${r.shown.specHash}/${c.hash}`} version={reviewed(r.shown)} arming={arming} note={noteOf(dec?.error, r)}
      action={block?.machines ? primary("Open machine", onMachines) : (
        <>
          {dismiss}
          {lines.length > 0 && primary(busy === "approveChange" ? "Approving…" : "Approve change", () => act("approve"), !!block, !!busy || r.stale)}
        </>
      )}>
      <div className="details">
        {block && <p className="warn-text">{block.text}</p>}
        {r.since.length > 0 && <Since key={reviewed(r.shown)} lines={r.since} />}
        <ChangeBody m={m} job={r.shown.job} change={c} command />
        <ShowIn item={item} onShow={onShow} />
      </div>
    </Pane>
  );
}

const NO_FIT = "This request no longer fits Lydra's settings. Dismiss it and ask your agent again.";

/** Folder and file names, shown as a job's folder is; `~` needs no quotes. */
const names = (list: string[]) => cmdText(list, /^[A-Za-z0-9_@%+=:,./~-]+$/);
const Name = ({ x }: { x: string }) => <span className="mono cmd"><CmdText text={names([x])} /></span>;

/** One asked value: now and then new, or a list's added and removed entries, and what the setting does. */
function Asked({ field, was, value, share }: { field: SetupField | undefined; was: SetupValue; value: SetupValue; share?: Share }) {
  if (!fits(field, value)) return <dd>{claimText(valueText(field, value))}</dd>;
  const help = field.help && <span className="small-line dim">{field.help}</span>;
  const who = share && (
    <span className="small-line">
      {share.isNew && "New group. "}
      {share.names.length > 1 ? <WillShare names={share.names.map(claimText)} environments={share.environments} />
        : <>Only <bdi>{claimText(share.names[0] ?? "")}</bdi> is in it, so nothing is shared yet.</>}
    </span>
  );
  if (field.kind !== "list") return <dd><bdi className="t-red">{claimText(valueText(field, was))}</bdi> <ArrowRightIcon /><span className="sr-only">to</span> <bdi className="t-green">{claimText(valueText(field, value))}</bdi>{who}{help}</dd>;
  const { added, removed } = listDiff(was as string[], value as string[]);
  return (
    <dd>
      {added.map((x) => <span key={`a${x}`} className="now"><b className="t-green">Added:</b> <Name x={x} /></span>)}
      {removed.map((x) => <span key={`r${x}`} className="was"><b className="t-red">Removed:</b> <Name x={x} /></span>)}
      {!added.length && !removed.length && "Same entries, new order"}
      {help}
    </dd>
  );
}

/** A waiting setup request: who asked, its note, then each group's values. */
function Setup({ item, onShow, setup, ask, dec, arming, onDecide }: DetailProps & { setup: SetupView; ask: SetupAsk }) {
  const field = (k: string) => setup.fields.find((f) => f.key === k);
  /** What turning reviews on starts: the asked value, or else the current one. */
  const willReview = (a: SetupAsk) => {
    if (a.changes["review.enabled"] !== true) return undefined;
    const value = (k: string) => a.changes[k] ?? field(k)?.value;
    const on = BRANDS.filter((by) => value(`review.${by}.on`) === true);
    const calls = value("review.limits.dailyCalls");
    if (!on.length || typeof calls !== "number") return undefined;
    const who = on.map((by) => `${WHO[by].name} reviews your ${WHO[by].name} sessions`).join(" and ");
    return `After you approve, ${who}, up to ${count(calls, "call")} in a daily review${on.length > 1 ? " each, on your own plans" : ", on your own plan"}.`;
  };
  const snap = (a: SetupAsk): Read => {
    const asked = setup.fields.filter((f) => f.key in a.changes);
    const seen = { ...context(a.changes, setup.fields), ...Object.fromEntries(asked.map((f) => [f.key, f.value])) };
    return { ask: a, seen, shares: shares(a.changes, setup.fields), will: willReview(a) };
  };
  const version = (r: Read) => JSON.stringify([r.ask.hash, r.ask.why, r.ask.changes, r.seen, r.shares, r.will]);
  // As a job change: a replaced request or a changed current value never swaps what is under the owner's click.
  const live = snap(ask);
  const [kept, setKept] = useState(live);
  const [read, setRead] = useState<Read | null>(null);
  const busy = running(dec);
  const differs = version(kept) !== version(live);
  // An approval changes the current values itself, so nothing is said while it runs.
  const stale = differs && !busy;
  const view = differs ? kept : live;
  const shown = view.ask;
  const since = read ? askSince(read, view, setup.fields, names) : [];
  const keys = Object.keys(shown.changes);
  const misfit = keys.some((k) => !fits(field(k), shown.changes[k]));
  // In the published order; a key that is gone has no group.
  const known = setup.fields.filter((f) => f.key in shown.changes);
  const gone = keys.filter((k) => !field(k));
  const groups = [...new Set(known.map((f) => f.group)), ...(gone.length ? [""] : [])];
  const who = shown.addedBy && shown.addedBy.app !== "owner" ? claimText(shown.addedBy.appName) : null;
  const act = (a: "approve" | "dismiss") => onDecide(a === "approve" ? "approveSetup" : "dismissSetup", () => api.setupAct(a, shown.hash, view.seen));
  const approve = shown.changes["review.enabled"] === true ? "Approve and enable" : "Approve";
  return (
    <Pane arm={version(view)} version={version(view)} arming={arming}
      note={(stale || since.length > 0 || dec?.error) && (
        <>
          {stale && <Stale onShow={showNew(() => { setRead(kept); setKept(live); })} />}
          {since.length > 0 && <Changed key={version(view)} lines={since} />}
          {dec?.error && !stale && <p className="hot-text" role="alert">{dec.error}</p>}
        </>
      )}
      action={(
        <>
          <button type="button" className="btn aside" aria-disabled={!!busy || stale || undefined} data-busy={busy === "dismissSetup" || undefined}
            onClick={() => { if (!busy && !stale) act("dismiss"); }}>
            {busy === "dismissSetup" ? "Dismissing…" : "Dismiss"}
          </button>
          {primary(busy === "approveSetup" ? "Approving…" : approve, () => act("approve"), misfit, !!busy || stale)}
        </>
      )}>
      <div className="details">
        {misfit && <p className="warn-text">{NO_FIT}</p>}
        {since.length > 0 && <Since key={version(view)} lines={since} />}
        <div className="box facts">
          <Fact name="Requested by">{who ?? "An agent"}</Fact>
          <Fact name="Requested">{timeText(shown.created)}</Fact>
        </div>
        {shown.why && (
          <section aria-label={`${who ?? "Agent"}'s note`}>
            <h3>{who ?? "Agent"}'s note</h3>
            <blockquote className="box" dir="auto">{claimText(shown.why)}</blockquote>
          </section>
        )}
        {view.will && <p>{view.will}</p>}
        {groups.map((g) => {
          const rows = g ? known.filter((f) => f.group === g).map((f) => f.key) : gone;
          return (
            <section key={g} aria-label={g || "No longer in Lydra"}>
              <h3>{g || "No longer in Lydra"}</h3>
              <div className="box">
                <dl className="kv diff">
                  {rows.map((k) => (
                    <Fragment key={k}>
                      <dt>{field(k)?.label ?? claimText(k)}</dt>
                      <Asked field={field(k)} was={view.seen[k]} value={shown.changes[k]} share={view.shares[k]} />
                    </Fragment>
                  ))}
                </dl>
              </div>
            </section>
          );
        })}
        <ShowIn item={item} onShow={onShow} />
      </div>
    </Pane>
  );
}

function FailedJob({ item, d, m, j, fmt, act, dec, arming, onShow, onDismissJob }: JobProps) {
  return (
    <Pane arm={j.run.lastRunAt ?? ""} arming={arming} note={noteOf(dec?.error)}
      action={(
        <>
          <button type="button" className="btn aside" aria-disabled={j.running || act?.busy || undefined} onClick={() => { if (!j.running && !act?.busy) onDismissJob(j); }}>Dismiss</button>
          {act && primary(act.pin, act.run, false, act.busy)}
        </>
      )}>
      <div className="details">
        {m.state === "mismatch" && <p className="warn-text">{blockOf(m)!.text}</p>}
        <p className={j.running ? "" : "hot-text"}>{j.running ? `Running since ${timeText(j.run.lastRunAt)}` : lastRunText(j)?.text.replace(/^Last run failed/, "Failed")}{m.name && ` on ${m.name}`}</p>
        <Command text={cmdText(j.job.cmd)} />
        <RunOutput key={j.run.lastRunAt} d={d} m={m} j={j} fmt={fmt} />
        <p className="dim">Know about it already? Dismiss hides it here until the job works again or fails in another way.</p>
        <ShowIn item={item} onShow={onShow} />
      </div>
    </Pane>
  );
}

function Body({ action, note, arming, children }: { action?: ReactNode; note?: ReactNode; arming?: boolean; children: ReactNode }) {
  return <Pane arm="" arming={arming} note={note} action={action}><div className="details">{children}</div></Pane>;
}

export default function NeedsDetails(p: DetailProps) {
  const { item, d, status, act, dec, onShow } = p;
  const k = hostKey(item.host);
  const failed = noteOf(dec?.error);
  const main = act && primary(act.pin, act.run, false, act.busy);
  const m = d.view?.machines.find((x) => x.name === item.host);
  if (item.type === "approval" || item.type === "change" || item.type === "job") {
    const j = d.jobs[k]?.find((x) => x.job.name === item.name);
    if (!m || !j) return null;
    const Part = item.type === "approval" ? Approval : item.type === "change" && j.change ? Change : item.type === "job" ? FailedJob : null;
    return Part && <Part {...p} m={m} j={j} />;
  }
  if (item.type === "setup") {
    const ask = d.setup?.waiting;
    return ask ? <Setup {...p} setup={d.setup!} ask={ask} /> : null;
  }
  if (item.type === "channel") {
    const c = d.channels[k]?.find((x) => x.name === item.name);
    const r = c && latest(c);
    const failed = failOf(r?.error ?? null, c?.kind);
    return (
      <Body arming={p.arming} action={primary("Open channel", onShow)}>
        <div className="box facts">
          <Fact name="Machine">{hostLabel(item.host)}</Fact>
          {/* Not where the title already says all of it. */}
          {item.head.toLowerCase() !== `${item.name}: ${failed.text}`.toLowerCase() && <Fact name="Reason">{failed.text}</Fact>}
          <Fact name="Time">{timeText(r?.at ?? null)}</Fact>
        </div>
        {failed.hint && <p>{failed.hint}</p>}
      </Body>
    );
  }
  if (item.type === "machine") {
    return (
      <Body arming={p.arming} action={primary("Open machine", p.onMachines)}>
        {m && <p>{m.state === "pin" ? "Its certificate isn't the one you trusted. Before you trust the new one, make sure someone changed it on purpose."
          : m.state === "refused" ? "It no longer accepts this computer's token." : machineLine(m).text}</p>}
        {m?.url && <div className="box facts"><Fact name="Address" mono>{m.url}</Fact></div>}
      </Body>
    );
  }
  if (item.type === "hub") {
    const daemon = d.view?.daemon;
    return (
      <Body arming={p.arming} action={main} note={failed}>
        {(daemon === "turnedOff" || daemon === "translocated") && (
          <p>
            {daemon === "turnedOff" ? (MAC ? "The background hub is turned off in Login Items. Turn on lydrad there." : "The background hub is turned off.")
              : "Move Lydra to Applications and open it again. The background hub can't start from a download folder."}
          </p>
        )}
        <p className="dim">Until it runs, scripts and agents can't send notifications, and jobs don't run.</p>
        <ShowIn item={item} onShow={onShow} />
      </Body>
    );
  }
  if (item.type === "review") {
    return (
      <Pane arm={item.run?.startedAt ?? ""} arming={p.arming} note={failed}
        action={(
          <>
            {item.run && <button type="button" className="btn aside" onClick={() => p.onDismissRun(item.run!)}>Dismiss</button>}
            {primary(item.opens ? `Open ${item.opens}` : "Open Retro", onShow)}
          </>
        )}>
        <div className="details">
          <p className={item.run ? "hot-text" : "dim"}>{item.body}</p>
          {item.run && <p className="dim">Know about it already? Dismiss hides it here until the review works again or fails in another way.</p>}
        </div>
      </Pane>
    );
  }
  if (item.type === "signin") {
    const a: AccountStatus | undefined = status?.accounts.find((x) => x.id === item.name);
    if (!a) return null;
    return (
      <Body arming={p.arming} action={<OpenButton a={a} opening={p.opening.has(a.id)} onOpen={p.onOpen} long className="primary" />}
        note={p.openErrors[a.id] && <p className="open-error" role="alert">{p.openErrors[a.id]}</p>}>
        <p>Sign in to {shownName(a)} in Claude.</p>
        {p.otherRunning(a.id) && <p className="dim">{SIGN_IN_NOTE}</p>}
        <ShowIn item={item} onShow={onShow} />
      </Body>
    );
  }
  if (item.type === "sync") {
    return (
      <Body arming={p.arming} action={main} note={failed}>
        <p className="hot-text">{status?.syncLine}</p>
        <p className="dim">{status?.sync?.sharedLogin ? SAME_LOGIN_NOTE : "Accounts don't share their sessions until a sync works."}</p>
        <ShowIn item={item} onShow={onShow} />
      </Body>
    );
  }
  if (item.type === "file") {
    return (
      <Body arming={p.arming}>
        <p className="hot-text">{item.text}</p>
        <div className="box facts"><Fact name="File"><Folder path={status?.accountsPath ?? ""} /></Fact></div>
        <p className="dim">Fix the file. Lydra reads it again by itself.</p>
        <ShowIn item={item} onShow={onShow} />
      </Body>
    );
  }
  return (
    <Body arming={p.arming} action={primary("Open Accounts", onShow)}>
      <p>{item.text}</p>
      {/* Claude loads the signed-in account's tasks only, so a task in an old folder cannot be changed there. */}
      <p className="dim">The details of each account list its scheduled tasks.{item.head !== "Task never runs" && " Change them in Claude."}</p>
    </Body>
  );
}
