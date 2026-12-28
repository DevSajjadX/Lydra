// The Retro place: four tabs of rows beside their details, and one screen for each state without them.
import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import * as api from "../api";
import { MAC, thisComputer, ThisComputer } from "../system";
import type { ToolsOp, Keyed, ReviewAnswered, ReviewBox, ReviewData, Reviewer, ReviewPreviews, ReviewView } from "../types";
import type { Tools } from "../useTools";
import { isDirty } from "./Discard";
import { ChevronRightIcon } from "./icons";
import { Answered, outcomeText, Proposal } from "./ReviewProposals";
import { useAct, type ReviewActions } from "./ReviewParts";
import { RunDetails, type Look } from "./ReviewRuns";
import { FirstTime, SETUP, SetupDetails, type SetupRow } from "./ReviewSetup";
import { atText, brandsOn, count, dayLabel, fileLabel, LEVEL, mixed, MODE, modelName, monthLabel, runLine, titleOfBox, troubles, whenText, WHO } from "./reviewText";
import TwoPane from "./TwoPane";
import { useRoving } from "./useRoving";
import { Empty, Failed, Loading } from "./Views";

export type ReviewTab = "proposals" | "answered" | "runs" | "setup";
const TABS: [ReviewTab, string][] = [["proposals", "Proposals"], ["answered", "Answered"], ["runs", "Runs"], ["setup", "Setup"]];

/** The states with tabs, rows and details. */
export const hasPanes = (v: ReviewView | null) => !!v && !!v.data && (v.state === "on" || v.state === "disabled" || v.state === "older");

const NEXT = "next";
const NO_LOOK: Look = { preview: null, error: null };
const rowIds = (data: ReviewData, tab: ReviewTab): string[] =>
  tab === "proposals" ? [...data.proposals, ...data.saved].map((b) => b.key)
    : tab === "answered" ? data.answered.map((a) => a.key)
    : tab === "runs" ? [NEXT, ...data.runs.map((r) => r.key)]
    : Object.keys(SETUP);

/** The title of the open row's details. */
export function reviewHead(v: ReviewView | null, tab: ReviewTab, id: string | null): string | null {
  const data = v?.data;
  if (!data || !id) return null;
  if (tab === "setup") return SETUP[id as SetupRow] ?? null;
  if (tab === "runs") {
    if (id === NEXT) return data.running ? "Running" : "Next review";
    const r = data.runs.find((x) => x.key === id);
    return r ? `${MODE[r.mode]} review, ${whenText(r.startedAt).replace(/^(Today|Yesterday),/, (d) => d.toLowerCase().slice(0, -1))}` : null;
  }
  const box = (tab === "answered" ? data.answered : [...data.proposals, ...data.saved]).find((b) => b.key === id);
  return box ? titleOfBox(box) : null;
}

function Row({ id, title, sub, selected, onSelect, onShow }: {
  id: string;
  title: string;
  sub: ReactNode[];
  selected: boolean;
  onSelect: (id: string) => void;
  onShow: (id: string, focus: boolean) => void;
}) {
  return (
    <div role="row" className="lrow need" data-row data-row-id={`review/${id}`} tabIndex={-1} aria-selected={selected} aria-current={selected || undefined}
      onFocus={(e) => e.target === e.currentTarget && onSelect(id)}
      onClick={() => onShow(id, false)}
      onKeyDown={(e) => { if (e.key === "Enter" && e.target === e.currentTarget) { e.preventDefault(); onShow(id, true); } }}>
      <span role="gridcell" className="need-cell">
        <span className="lrow-main">
          <b className="clamp">{title}</b>
          <span className="a-sub">{sub.filter(Boolean).map((s, i) => <span key={i}>{s}</span>)}</span>
        </span>
      </span>
      <span className="need-go" aria-hidden="true"><ChevronRightIcon /></span>
    </div>
  );
}

const Group = ({ title }: { title: string }) => <div role="row"><div role="gridcell"><h2 className="group-h">{title}</h2></div></div>;

function Tabs({ tab, waiting, onTab }: { tab: ReviewTab; waiting: number | null; onTab: (t: ReviewTab) => void }) {
  const roving = useRoving<HTMLDivElement>(true);
  return (
    <div className="segments review-tabs" role="group" aria-label="Retro" {...roving} onKeyDown={roving.onKeyDown}>
      {TABS.map(([t, label]) => (
        <button key={t} type="button" data-row aria-pressed={tab === t} onClick={() => onTab(t)}>
          {label}{t === "proposals" && <span className="dim"> {waiting}</span>}
        </button>
      ))}
    </div>
  );
}

interface Props extends ReviewActions {
  view: ReviewView | null;
  error: string | null;
  tab: ReviewTab;
  /** `row`: the one to select there. `quiet`: nobody pressed anything, so the focus stays. */
  onTab: (tab: ReviewTab, row?: string, quiet?: boolean) => void;
  selected: string | null;
  /** The list shows the row's details beside it, or in its place. */
  detailsOn: boolean;
  narrow: boolean;
  open: boolean;
  setSelected: (id: string | null) => void;
  onSelect: (id: string) => void;
  onShow: (id: string, focus: boolean) => void;
  /** The title above the details, below 900 px. */
  head: ReactNode;
  foot: ReactNode;
  tools: Tools;
  /** The hub's own callout, with the button that turns it on. */
  hubCallout: ReactNode;
  onMachine: () => void;
  onNotifications: () => void;
  onAgents: () => void;
}

export default function Review(p: Props) {
  const { tools, view, error, tab, onTab, selected, narrow, setSelected, refresh, say } = p;
  const actions = { refresh, say };
  const move = useAct(actions);
  const roving = useRoving<HTMLDivElement>();
  const data = hasPanes(view) ? view!.data! : null;
  /** The proposal on screen, so a typed edit stays when it is answered elsewhere. */
  const kept = useRef<Keyed<ReviewBox>>(undefined);

  const [look, setLook] = useState(NO_LOOK);
  // It is out of date once the user leaves the row.
  const onNext = tab === "runs" && selected === NEXT;
  useEffect(() => {
    if (!onNext) setLook(NO_LOOK);
  }, [onNext]);
  // A run that starts or ends makes a preview old, also one still being read.
  const asked = useRef(0);
  useEffect(() => {
    asked.current++;
    setLook(NO_LOOK);
  }, [data?.running?.startedAt, data?.runs[0]?.key]);
  const preview = async () => {
    if (!onNext) p.onShow(NEXT, true);
    setLook({ preview: "loading", error: null });
    const mine = ++asked.current;
    try {
      const found = await api.review<ReviewPreviews>({ op: "preview" });
      if (mine !== asked.current) return;
      setLook({ preview: found, error: null });
      say("Preview ready. No calls were made.");
    } catch (e) {
      if (mine === asked.current) setLook({ preview: null, error: String(e) });
    }
  };

  /** Where the selected row stood, and whether it was being applied, at the last render. */
  const last = useRef<{ tab: ReviewTab; id: string | null; at: number; applying: boolean }>({ tab, id: null, at: 0, applying: false });
  useLayoutEffect(() => {
    if (!data) return;
    const ids = rowIds(data, tab);
    const was = last.current;
    const at = selected ? ids.indexOf(selected) : -1;
    const box = tab === "proposals" ? [...data.proposals, ...data.saved].find((b) => b.key === selected) : undefined;
    last.current = { tab, id: selected, at: at >= 0 ? at : was.at, applying: box?.apply?.state === "applying" };
    if (at >= 0) return;
    if (selected) {
      // A typed text stays on screen with its row gone.
      if (isDirty()) return;
      // The one that was being applied is followed to its answer.
      if (was.applying && was.id === selected && data.answered.some((a) => a.key === selected && a.outcome === "applied")) {
        say("Applied.");
        return onTab("answered", selected, true);
      }
      // The row left: the one that took its place.
      setSelected(was.tab === tab && was.id === selected ? ids[Math.min(was.at, ids.length - 1)] ?? null : null);
    } else if (!narrow && ids.length) setSelected(tab === "runs" ? ids[1] ?? ids[0] : ids[0]);
  });

  if (!view) {
    return error ? <Failed retry={() => void refresh()}>Could not read Retro: {error}</Failed> : <Loading label="Loading Retro" />;
  }
  // "new" while an install runs is only the moment before Lydra enables it.
  const fresh = view.state === "new" || (view.state === "missing" && !view.older);
  const queued = fresh ? tools.view?.retro : null;
  if (fresh && !tools.view && !tools.error) return <Loading label="Loading Retro" />;
  if (queued?.wanted) {
    const again = async (op: ToolsOp) => {
      await api.tools(op).catch(() => {});
      await Promise.all([tools.refresh(), refresh()]);
    };
    return (
      <Empty title={queued.working || !queued.problem ? "Retro is being installed" : "Retro waits to be installed"}>
        <p className="dim" role="status">{queued.working || !queued.problem ? "Lydra downloads it once. This page opens when it is ready." : `${queued.problem} Lydra also tries again by itself.`}</p>
        <div className="acts">
          {!queued.working && queued.problem && <button type="button" className="btn" onClick={() => void again({ op: "update", tool: "retro" })}>Try again</button>}
          <button type="button" className="btn" onClick={() => void again({ op: "set", tool: "retro", on: false })}>Don't install Retro</button>
        </div>
      </Empty>
    );
  }
  if (fresh) return <FirstTime key={String(!data || data.noSettings)} view={view} onAgents={p.onAgents} {...actions} />;
  if (!data) {
    const retry = <button type="button" className="btn" onClick={() => void refresh()}>Try again</button>;
    const [title, text, act]: [string, string, ReactNode] =
      view.state === "needsHub" ? ["Retro needs the background hub.", "The hub runs the reviews.", <button key="m" type="button" className="btn" onClick={p.onMachine}>Open {MAC ? ThisComputer : thisComputer}</button>]
        : view.state === "needsClaude" ? [`Retro needs the claude or the codex command on ${thisComputer}.`, "Install Claude Code or Codex, then try again.", retry]
        : view.state === "missing" ? [`An older Retro runs on ${thisComputer}.`, "Download Lydra's Retro first. Then you see what would move. The old one stays as it is until you move it.",
          <button key="d" type="button" className="btn primary" aria-disabled={!!move.busy || undefined} data-busy={!!move.busy || undefined} onClick={() => { if (!move.busy) void move.run({ op: "download" }, "Retro downloaded."); }}>{move.busy ? "Downloading…" : "Download Retro"}</button>]
        : view.state === "unsupported" ? ["Retro works on macOS and Linux. Windows comes later.", "", null]
        : view.state === "older" && !view.problem ? [`An older Retro runs on ${thisComputer}.`, "Lydra can't find its folder, so it can't move it here. Turn the old one off, then try again.", retry]
        : ["Retro could not be read.", "", retry];
    return (
      <>
        {view.state === "needsHub" && p.hubCallout}
        {error && <Failed retry={() => void refresh()}>{error}</Failed>}
        {move.error && <p className="error" role="alert">{move.error}</p>}
        <Empty title={title}>
          {(view.problem || text) && <p className="dim">{view.problem || text}</p>}
          {act}
        </Empty>
      </>
    );
  }

  const readOnly = view.state === "older";
  const ids = rowIds(data, tab);
  const on = brandsOn(data.config);
  const stuck = troubles(view);
  const waits = (by: Reviewer) => (on.length > 1 ? `${WHO[by].name} reviews are waiting` : "Reviews are waiting");
  const row = { onSelect: p.onSelect, onShow: p.onShow };
  const brandOf = (list: { by: Reviewer }[]) => { const both = mixed(list); return (x: { by: Reviewer }) => (both ? WHO[x.by].name : ""); };
  const openBoxes = [...data.proposals, ...data.saved];
  const openBrand = brandOf(openBoxes);
  const boxRow = (b: Keyed<ReviewBox>) => (
    <Row key={b.key} id={b.key} title={titleOfBox(b)} selected={selected === b.key} {...row}
      sub={b.apply ? [openBrand(b), b.apply.state === "applying" ? "Applying…" : <span className="hot-text">Could not apply</span>]
        : [openBrand(b), LEVEL[b.level], MODE[b.mode], b.date && dayLabel(b.date), fileLabel(b.files)]} />
  );

  // A brand whose files cannot be read shows as empty, so nothing may say that nothing waits.
  const unread = !!data.unreadable;
  const blank = unread && !ids.length;
  const lostList = <Failed retry={() => void refresh()}>{view.problem ?? "Lydra can't read the review files."} {tab === "answered" ? "Answers" : "Proposals"} may be missing here.</Failed>;
  let list: ReactNode;
  if (tab === "proposals") {
    list = blank ? lostList : !ids.length ? (
      <Empty title="No proposals wait">
        <p className="dim">{view.state === "on" && view.nextRunAt && !data.noSettings ? `The next review runs ${atText(view.nextRunAt)}.` : "No review runs now."}</p>
      </Empty>
    ) : (
      <>
        {data.proposals.length > 0 && <Group title="Waiting" />}
        {data.proposals.map(boxRow)}
        {data.saved.length > 0 && <Group title="Saved for later" />}
        {data.saved.length > 0 && <div role="row"><div role="gridcell"><p className="dim small review-note">These were over your limit. {mixed(data.saved) ? "The next Claude and ChatGPT reviews that read sessions each rank their own again" : "The next review that reads sessions ranks them again"}, highest level first.</p></div></div>}
        {data.saved.map(boxRow)}
      </>
    );
  } else if (tab === "answered") {
    const brand = brandOf(data.answered);
    const answer = (a: Keyed<ReviewAnswered>) => (
      <Row key={a.key} id={a.key} title={titleOfBox(a)} selected={selected === a.key} sub={[brand(a), outcomeText(a), dayLabel(a.at)]} {...row} />
    );
    list = blank ? lostList : !ids.length ? <Empty title="Nothing answered yet" /> : data.answered.flatMap((a, i) => {
      const month = monthLabel(a.at);
      return i && monthLabel(data.answered[i - 1].at) === month ? [answer(a)] : [<Group key={`m-${month}-${i}`} title={month} />, answer(a)];
    });
  } else if (tab === "runs") {
    // What each brand's last run left.
    const waiting = on.reduce((n, by) => n + (data.runs.find((r) => r.by === by)?.sessionsWaiting ?? 0), 0);
    const brand = brandOf(data.runs);
    list = (
      <>
        <Group title={data.running ? "Now" : "Waiting"} />
        <Row id={NEXT} selected={selected === NEXT} {...row}
          title={data.running ? "Running" : "Next review"}
          sub={data.running ? [brand(data.running) || (on.length > 1 ? WHO[data.running.by].name : ""), MODE[data.running.mode], `started ${atText(data.running.startedAt)}`]
            : [view.state === "on" && view.nextRunAt && !data.noSettings ? atText(view.nextRunAt) : "Not planned", waiting ? `${count(waiting, "session")} ${waiting === 1 ? "waits" : "wait"}` : ""]} />
        {data.runs.length > 0 && <Group title="Past runs" />}
        {data.runs.map((r) => (
          <Row key={r.key} id={r.key} title={whenText(r.startedAt)} selected={selected === r.key} {...row}
            sub={[brand(r), MODE[r.mode], r.result === "failed" ? <span className="hot-text">Failed</span> : runLine(r)]} />
        ))}
      </>
    );
  } else {
    const c = data.config;
    const out = stuck.find((x) => x.signedOut);
    const bad = (text: string) => <span className="hot-text">{text}</span>;
    const brandSub = (by: Reviewer) => data.noSettings ? bad("Can't be read") : !c[by].on ? "Off"
      : view.brands?.[by].signedIn === false ? bad("Signed out")
      : stuck.some((x) => x.by === by) ? bad("Can't run")
      : `${modelName(by, c[by].model)}, ${c[by].effort} effort`;
    const sub: Record<SetupRow, ReactNode> = {
      status: readOnly ? "Older version" : view.state === "disabled" ? "Disabled" : out ? bad(`${WHO[out.by].name} is signed out`) : data.noSettings ? bad("Settings can't be read") : stuck.length ? bad(waits(stuck[0].by)) : "On",
      claude: brandSub("claude"),
      chatgpt: brandSub("chatgpt"),
      schedule: view.time ? `Every day at ${view.time}` : "Not set",
      limits: data.noSettings ? bad("Can't be read") : `${count(c.limits.dailyCalls, "call")}, ${count(c.limits.dailyProposals, "proposal")} a day${on.length > 1 ? " each" : ""}`,
      reads: data.noSettings ? bad("Can't be read") : `${count(c.folders.workRoots.length, "project folder")}, ${count(c.folders.skillRoots.length, "skill folder")}`,
      about: "What it does, reads and costs",
    };
    list = (Object.keys(SETUP) as SetupRow[]).map((k) => <Row key={k} id={k} title={SETUP[k]} sub={[sub[k]]} selected={selected === k} {...row} />);
  }

  let details: ReactNode = null;
  const id = selected;
  if (id && p.detailsOn) {
    if (tab === "setup") {
      details = <SetupDetails key={id} row={id as SetupRow} view={view} {...actions} onNotifications={p.onNotifications} onBrand={(by) => onTab("setup", by)} onAgents={p.onAgents}
        onMove={{ busy: move.busy === "takeOver", error: move.error, run: () => void move.run({ op: "takeOver" }, view.state === "older" ? "Moved to Lydra." : "The old one is stopped.") }} />;
    } else if (tab === "runs") {
      const run = data.runs.find((r) => r.key === id);
      if (run || id === NEXT) {
        details = <RunDetails key={id} data={data} run={run} nextRunAt={data.noSettings ? null : view.nextRunAt} canRun={view.state === "on" && !data.noSettings} readOnly={readOnly} {...actions}
          look={look} onLook={() => void preview()} onProposals={() => onTab("proposals")} onLimits={() => onTab("setup", "limits")} />;
      }
    } else if (tab === "answered") {
      const item = data.answered.find((a) => a.key === id);
      if (item) details = <Answered key={id} item={item} brand={mixed(data.answered)} readOnly={readOnly} {...actions} />;
    } else {
      const box = [...data.proposals, ...data.saved].find((b) => b.key === id) ?? (kept.current?.key === id ? kept.current : undefined);
      if (box) {
        kept.current = box;
        details = <Proposal key={id} box={box} brand={mixed(openBoxes)} readOnly={readOnly} {...actions} />;
      }
    }
  }

  return (
    <TwoPane
      open={p.open}
      label={reviewHead(view, tab, selected) ? "Details" : undefined}
      top={(
        <div className="list-top">
          <Tabs tab={tab} waiting={data.proposals.length || !unread ? data.proposals.length : null} onTab={onTab} />
          {(readOnly && tab !== "setup") && (
            <p className="dim small review-note">Read only until you move it. <button type="button" className="show-in" onClick={() => onTab("setup", "status")}>Move it to Lydra<ChevronRightIcon /></button></p>
          )}
          {view.state === "disabled" && tab !== "setup" && (
            <p className="dim small review-note">Retro is disabled, so no review runs. <button type="button" className="show-in" onClick={() => onTab("setup", "status")}>Open Status<ChevronRightIcon /></button></p>
          )}
          {tab !== "setup" && stuck.map((x) => x.signedOut ? (
            <p key={x.by} className="hot-text small review-note">{WHO[x.by].name} is signed out on {thisComputer}. <button type="button" className="show-in" onClick={() => onTab("setup", "status")}>See how to sign in<ChevronRightIcon /></button></p>
          ) : (
            <p key={x.by} className="hot-text small review-note">{x.problem} <button type="button" className="show-in" onClick={() => onTab("setup", x.by)}>Open {WHO[x.by].name} sessions<ChevronRightIcon /></button></p>
          ))}
          {view.problem && tab !== "setup" && !blank && <p className="warn-text small review-note">{view.problem}</p>}
          {error && <Failed retry={() => void refresh()}>{error}</Failed>}
        </div>
      )}
      list={<div role={ids.length ? "grid" : undefined} className="needs-grid" aria-label={ids.length ? TABS.find(([t]) => t === tab)![1] : undefined} ref={roving.ref} onFocus={roving.onFocus} onKeyDown={roving.onGridKeyDown}>{list}</div>}
      foot={p.foot}
      details={<>{p.head}{details}</>}
    />
  );
}
