// Settings, Tools: Lydra Band's switch, the way to Retro, and each tool's version and update.
import { useState, type ReactNode } from "react";
import * as api from "../api";
import { ThisComputer } from "../system";
import type { ReviewView, ToolName, ToolState } from "../types";
import type { Tools } from "../useTools";
import { ChevronRightIcon } from "./icons";

interface Props {
  tools: Tools;
  review: ReviewView | null;
  onRetro: () => void;
}

/** The one line under a tool's name, and the button that solves it. */
function stateOf(t: ToolState, idle: string): { text: string; bad?: boolean; act?: string } {
  // One turned off meanwhile still ends its download, which is no news.
  if (t.working && (t.wanted || idle === "On")) return { text: t.wanted ? "Installing…" : "Updating…" };
  if (t.problem) return { text: t.problem, bad: true, act: "Try again" };
  if (t.wanted) return { text: "Waiting to install" };
  if (t.newer && idle === "On") return { text: `Version ${t.newer} installs by itself` };
  return { text: idle };
}

export default function ToolsGroup({ tools, review, onRetro }: Props) {
  const { view, error, refresh, checkError, clearCheck } = tools;
  const [busy, setBusy] = useState<string | null>(null);
  const [failed, setFailed] = useState<Partial<Record<ToolName, string>>>({});
  const run = async (tool: ToolName, key: string, call: () => Promise<unknown>) => {
    if (busy) return;
    setBusy(key);
    setFailed((f) => ({ ...f, [tool]: undefined }));
    try {
      await call();
      // The list was read again.
      if (key.endsWith("/update")) clearCheck();
    } catch (e) {
      setFailed((f) => ({ ...f, [tool]: String(e) }));
    }
    await refresh();
    setBusy(null);
  };
  const button = (tool: ToolName, name: string, label: string) => {
    const mine = busy === `${tool}/update`;
    return (
      <button type="button" className="btn" aria-label={`${label}, ${name}`} aria-disabled={!!busy || undefined} data-busy={mine || undefined}
        onClick={() => void run(tool, `${tool}/update`, () => api.tools({ op: "update", tool }))}>{mine ? "Updating…" : label}</button>
    );
  };
  const about = (tool: ToolName, name: string, t: ToolState, s: ReturnType<typeof stateOf>, hint: ReactNode) => {
    // The same words stand in the state once it was read again.
    const late = failed[tool] !== t.problem ? failed[tool] : undefined;
    return { title: <>{name}{t.version && <span className="dim"> v{t.version}</span>}</>, hint, state: <span id={`${tool}-state`} className={s.bad ? "tool-note hot-text" : "hint"} role="status">{s.text}</span>, late: late && <p className="result bad" role="alert">{late}</p> };
  };
  if (!view) return error ? <Shell><div className="row"><span className="text hot-text">Could not read the tools: {error}</span><button type="button" className="btn" onClick={() => void refresh()}>Try again</button></div></Shell> : <Shell><div className="row tools-reading"><span className="hint">Reading…</span></div></Shell>;
  if (!view.supported || !view.band || !view.retro) return <Shell><div className="row"><div className="text"><span>Lydra Band and Retro</span><span className="hint">They work on macOS and Linux. Windows comes later.</span></div></div></Shell>;

  const { band, retro } = view;
  const on = band.on || band.wanted;
  const bs = !view.claude && !band.working ? { text: band.wanted ? "Waits for Claude Code. Lydra installs it once that is here." : "Needs Claude Code" } : stateOf(band, band.on ? "On" : "Off");
  const b = about("lydra-band", "Lydra Band", band, bs, "Limits, cost and tests above the message box in Claude Code.");
  const needsHub = `Needs the background hub. Turn it on in ${ThisComputer}.`;
  const rs = review?.state === "needsHub" ? { text: needsHub } as ReturnType<typeof stateOf> : stateOf(retro, review?.older ? "An older Retro runs here" : review?.state === "on" ? "On" : "Off");
  const r = about("retro", "Retro", retro, rs, "A daily look back at your sessions, with changes to suggest.");
  return (
    <Shell>
      <div className="row">
        <div className="text">
          <label htmlFor="tool-band">{b.title}</label>
          <span id="tool-band-hint" className="hint">{b.hint}</span>
          {b.state}
        </div>
        <span className="acts">
          {bs.act && button("lydra-band", "Lydra Band", bs.act)}
          <input id="tool-band" type="checkbox" role="switch" aria-describedby="tool-band-hint lydra-band-state" checked={on} disabled={band.on === null && !band.wanted} aria-disabled={!!busy || undefined}
            onChange={(e) => { const next = e.target.checked; void run("lydra-band", "lydra-band/set", () => api.tools({ op: "set", tool: "lydra-band", on: next })); }} />
        </span>
        {b.late}
      </div>
      <div className="row tool-retro">
        <button type="button" className="row nav" data-row-id="retro" onClick={onRetro}>
          <span className="text"><span>{r.title}</span><span className="hint">{r.hint}</span>{r.state}</span>
          <ChevronRightIcon />
        </button>
        {rs.act && <span className="acts">{button("retro", "Retro", rs.act)}</span>}
        {r.late}
      </div>
      {checkError && <p className="result bad" role="alert">{checkError}</p>}
    </Shell>
  );
}

const Shell = ({ children }: { children: ReactNode }) => (
  <section className="settings-group" aria-label="Tools">
    <h2 className="group-h">Tools</h2>
    <div className="box">{children}</div>
  </section>
);
