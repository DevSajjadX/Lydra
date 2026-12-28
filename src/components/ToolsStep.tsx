// The first-launch step: which built-in tools Lydra installs. Nothing is downloaded or runs before Continue.
import { useEffect, useId, useRef, useState } from "react";
import * as api from "../api";
import type { ReviewView } from "../types";
import type { Tools } from "../useTools";
import { Btn } from "./ReviewParts";
import { Pane, PaneBar } from "./TwoPane";

interface Props {
  tools: Tools;
  review: ReviewView | null;
  /** The answer is saved: resolves once the window knows it. */
  onDone: () => Promise<unknown>;
}

export default function ToolsStep({ tools, review, onDone }: Props) {
  const [band, setBand] = useState(true);
  const [retro, setRetro] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const id = useId();
  const head = useRef<HTMLHeadingElement>(null);
  useEffect(() => head.current?.focus(), []);
  const go = async () => {
    setBusy(true);
    setError(null);
    try {
      await api.tools({ op: "accept", band, retro });
      await onDone();
    } catch (e) {
      setError(`Could not save your choice: ${e}`);
      setBusy(false);
    }
  };
  const t = tools.view;
  // Read late, so each stands last in its row and moves no switch.
  const bandNote = !t ? null : !t.claude ? (band ? "Waits until Claude Code is installed." : null)
    : t.band?.version == null ? null
    : t.band.on ? (band ? "Already installed." : "Installed now. This turns it off.")
    : band ? "Installed, but off. This turns it on." : null;
  const retroNote = review?.state === "older" || review?.older ? "Your older Retro keeps running until you move it to Lydra."
    : review?.state === "on" ? (retro ? "Already on." : "Stays on. Turn it off in Retro.")
    : review?.state === "needsHub" && retro ? "Waits until the background hub is on." : null;
  const row = (key: string, name: string, on: boolean, set: (v: boolean) => void, what: string, note: string | null) => (
    <div className="row">
      <div className="text">
        <label htmlFor={`${id}-${key}`}>{name}</label>
        <span id={`${id}-${key}-why`} className="tool-lines">
          <span className="hint">{what}</span>
          {note && <span className="tool-note">{note}</span>}
        </span>
      </div>
      <input id={`${id}-${key}`} type="checkbox" role="switch" aria-describedby={`${id}-${key}-why`} checked={on} aria-disabled={busy || undefined}
        onChange={(e) => { if (!busy) set(e.target.checked); }} />
    </div>
  );
  return (
    <main className="main">
      <PaneBar><h1 ref={head} className="first" tabIndex={-1}>Choose your tools</h1></PaneBar>
      <div className="content flush">
        <Pane note={error ? <p className="hot-text" role="alert">{error}</p> : undefined}
          action={<Btn kind="primary" busy={busy} onClick={() => void go()}>{busy ? "Continuing…" : "Continue"}</Btn>}>
          <div className="column">
            <div className="details tools-step">
              <p>Lydra comes with two tools. Leave on the ones you want.</p>
              <div className="box">
                {row("band", "Lydra Band", band, setBand, "Your limits and costs, right above the message box in Claude Code.", bandNote)}
                {row("retro", "Retro", retro, setRetro, "Looks back at your sessions and suggests how your agents can do better.", retroNote)}
              </div>
              <p className="dim">You can change this later in Settings.</p>
            </div>
          </div>
        </Pane>
      </div>
    </main>
  );
}
