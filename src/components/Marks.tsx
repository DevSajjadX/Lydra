// The app's text theme: one color and one icon for each meaning, the same on every screen (DESIGN.md, "The Theme Rule").
import { Fragment, type ReactNode } from "react";
import type { ReviewAnswered, ReviewBox, ReviewRun } from "../types";
import { claimText } from "../hub";
import { CalendarIcon, CapIcon, CheckupIcon, DayIcon, DismissedIcon, EditedIcon, FailedIcon, FileIcon, HighIcon, LowIcon, MediumIcon, NotesIcon, NotRunIcon, OkIcon, StoppedIcon, UndoneIcon, WeekIcon } from "./icons";
import { fileLabel, LEVEL, MODE, runLine } from "./reviewText";

export type Tone = "red" | "amber" | "green" | "blue" | "violet" | "pink" | "rose" | "file" | "dim" | "ink";

/** A word with its color and icon: never the color alone. A screen reader hears a comma after it. */
export const Mark = ({ tone, icon, children }: { tone: Tone; icon?: ReactNode; children: ReactNode }) => (
  <span className={`mark t-${tone}`}>{icon}<span>{children}</span><span className="sr-only">, </span></span>
);

/** A word beside the marks that has no color of its own, like a date. */
export const Plain = ({ children }: { children: ReactNode }) => <span>{children}<span className="sr-only">, </span></span>;

const LEVELS: Record<ReviewBox["level"], [Tone, ReactNode]> = { high: ["red", <HighIcon />], medium: ["amber", <MediumIcon />], low: ["dim", <LowIcon />] };
const MODES: Record<ReviewBox["mode"], [Tone, ReactNode]> = { daily: ["blue", <DayIcon />], weekly: ["violet", <WeekIcon />], monthly: ["pink", <CalendarIcon />], notes: ["pink", <NotesIcon />], upkeep: ["amber", <CheckupIcon />], "": ["dim", null] };

export const LevelMark = ({ level }: { level: ReviewBox["level"] }) => <Mark tone={LEVELS[level][0]} icon={LEVELS[level][1]}>{LEVEL[level]}<span className="sr-only"> level</span></Mark>;
export const ModeMark = ({ mode }: { mode: ReviewBox["mode"] }) => (mode ? <Mark tone={MODES[mode][0]} icon={MODES[mode][1]}>{MODE[mode]}<span className="sr-only"> review</span></Mark> : null);
/** The icon of a kind of review, beside its name. */
export const ModeIcon = ({ mode }: { mode: ReviewBox["mode"] }) => <span className={`mode-icon t-${MODES[mode][0]}`}>{MODES[mode][1]}</span>;
export const FileMark = ({ files }: { files: string[] }) => (files.length ? <Mark tone="file" icon={<FileIcon />}>{claimText(fileLabel(files))}</Mark> : null);

export type Outcome = "applied" | "edited" | "dropped" | "undone";
/** An applied proposal the owner changed first is its own outcome. */
export const outcomeOf = (a: ReviewAnswered): Outcome => (a.outcome === "applied" && a.edits.length ? "edited" : a.outcome);
export const OUTCOME: Record<Outcome, [string, Tone, ReactNode]> = {
  applied: ["Applied", "green", <OkIcon />],
  edited: ["Edited and applied", "blue", <EditedIcon />],
  dropped: ["Dismissed", "rose", <DismissedIcon />],
  undone: ["Undone", "amber", <UndoneIcon />],
};
export const OutcomeMark = ({ a }: { a: ReviewAnswered }) => {
  const [text, tone, icon] = OUTCOME[outcomeOf(a)];
  return <Mark tone={tone} icon={icon}>{text}</Mark>;
};

/** A past run at a glance: did it work, what did it find, and did a limit end it. */
export function RunMark({ r }: { r: ReviewRun }) {
  const text = runLine(r);
  if (r.result === "failed") return <Mark tone="red" icon={<FailedIcon />}>{text}</Mark>;
  if (r.result === "skipped") return <Mark tone="dim" icon={<NotRunIcon />}>{text}</Mark>;
  if (r.result === "stopped") return <Mark tone="amber" icon={<StoppedIcon />}>{text}</Mark>;
  const limit = r.result === "calls" ? "Call limit" : r.result === "proposals" ? "Proposal limit" : "";
  return <><Mark tone="green" icon={<OkIcon />}>{text}</Mark>{limit && <Mark tone="amber" icon={<CapIcon />}>{limit}</Mark>}</>;
}

/** The same in one mark, for the row of a review. */
export function LastMark({ r }: { r: ReviewRun | undefined }) {
  const [tone, icon, text]: [Tone, ReactNode, string] = !r ? ["dim", <NotRunIcon />, "Not run yet"]
    : r.result === "failed" ? ["red", <FailedIcon />, "Last run failed"]
    : r.result === "stopped" ? ["amber", <StoppedIcon />, "Last run stopped"]
    : r.result === "skipped" ? ["dim", <NotRunIcon />, "Last run skipped"]
    : ["green", <OkIcon />, "Last run worked"];
  return <Mark tone={tone} icon={icon}>{text}</Mark>;
}

/** Code, bold words, and every word that may be a path: each run of characters is read once, so a long blob costs nothing. */
const RICH = /(`[^`\n]+`|\*\*[^*\s/()](?:[^*\n/()]{0,300}[^*\s/()])?\*\*|[\w@%+=:,.~/-]+)/;
/** `yes/no`, a date and a web address are no paths. */
const isPath = (t: string) => (t.includes("/")
  ? !t.includes("//") && (/^(~|\.{0,2})\/.*\w/.test(t) || /\.[a-z]\w*(:\d+)?$/i.test(t))
  : /^[\w.-]*\w\.(md|json|py|sh|tsx?|rs|toml|ya?ml)$/.test(t));

/** A model's text with its code, paths and bold words set apart. `raw`: every character shows, for text the owner approves. */
export function Rich({ text, raw = false }: { text: string; raw?: boolean }) {
  const inside = (p: string, n: number) => { const m = raw && <span className="t-dim">{p.slice(0, n)}</span>; return <>{m}{p.slice(n, -n)}{m}</>; };
  return (
    <>
      {claimText(text).split(RICH).map((p, i) => {
        if (i % 2 === 0) return p;
        if (p.startsWith("**")) return <b key={i}>{inside(p, 2)}</b>;
        if (p.startsWith("`")) return <code key={i}>{inside(p, 1)}</code>;
        const word = p.replace(/[.,:]+$/, "");
        return isPath(word) ? <Fragment key={i}><code>{word}</code>{p.slice(word.length)}</Fragment> : p;
      })}
    </>
  );
}
