// Retro's words and dates.
import { timeText } from "../hub";
import { thisComputer } from "../system";
import type { ReviewBox, ReviewConfig, Reviewer, ReviewMode, ReviewRun, ReviewView } from "../types";

/** The words of each brand: who reviews its sessions. */
export const WHO = {
  claude: {
    name: "Claude", plan: "your Claude plan", command: "claude",
    signIn: "Run claude in Terminal and sign in there.",
    needs: `Claude needs the claude command on ${thisComputer}.`,
    reads: "Reads your Claude sessions, your rules, skills, notes and agent files, and Claude's memory notes. What it reads goes to Claude, on your Claude plan.",
  },
  chatgpt: {
    name: "ChatGPT", plan: "your ChatGPT plan", command: "codex",
    signIn: "Run codex login in Terminal.",
    needs: `ChatGPT needs the codex command on ${thisComputer}.`,
    reads: "Reads your ChatGPT sessions, your Codex AGENTS.md, your agent files and the folders under What it reads. What it reads goes to ChatGPT, on your ChatGPT plan. ChatGPT cannot read the files that your Claude settings block.",
  },
} as const;

export const BRANDS: Reviewer[] = ["claude", "chatgpt"];
export const PROMISE = "Lydra sends your Claude sessions only to Claude, and your ChatGPT sessions only to ChatGPT. Rules you approve and files in your projects can be read by both.";
export const brandsOn = (c: ReviewConfig) => BRANDS.filter((b) => c[b].on);
/** A list names each item's brand only when it holds both. */
export const mixed = (list: { by: Reviewer }[]) => new Set(list.map((x) => x.by)).size > 1;
export const named = (brands: Reviewer[], join = " and ") => brands.map((b) => WHO[b].name).join(join);

/** Why a brand that is on cannot review: the one rule for Needs You and the views. */
export const troubles = (v: ReviewView) =>
  BRANDS.flatMap((by) => {
    const b = v.brands?.[by];
    if (!b || !(v.data?.config[by].on ?? by === "claude")) return [];
    // A ChatGPT sign-out matters only with something to review, or an unused codex command would warn for good.
    const last = v.data?.runs.find((r) => r.by === by);
    const signedOut = b.signedIn === false && (by === "claude" || last?.result === "failed" || !!last?.sessionsWaiting);
    return signedOut || b.problem ? [{ by, signedOut, problem: b.problem }] : [];
  });

const capital = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);
/** "Opus", "Sol", "GPT-6 Sol"; any other full name stays as it is. */
export const modelName = (by: Reviewer, model: string) => {
  if ((by === "claude" && !model.includes("-")) || model === "sol") return capital(model);
  const gpt = by === "chatgpt" && /^gpt-([\d.]+)-([a-z]+)$/.exec(model);
  return gpt ? `GPT-${gpt[1]} ${capital(gpt[2])}` : model;
};
export const modelLabel = (by: Reviewer, model: string) => `${by === "chatgpt" ? "ChatGPT: " : ""}${modelName(by, model)}`;

const MONTHS = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

export const MODE: Record<ReviewBox["mode"], string> = { daily: "Daily", weekly: "Weekly", monthly: "Monthly", notes: "Notes", "": "" };
export const LEVEL = { high: "High", medium: "Medium", low: "Low" } as const;
export const LEVELS = ["high", "medium", "low"] as const;
export const LEVEL_MEANS = { high: "Lost work or money, or keeps coming back", medium: "Cost you time or a correction", low: "Tidying up" } as const;

export const count = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

/** "28 Dec" for a day, "Dec 2026" for a month. Anything else as it came. */
export function dayLabel(date: string): string {
  const [y, m, d] = date.split("-").map(Number);
  const month = MONTHS[m - 1]?.slice(0, 3);
  if (!month) return date;
  return d ? `${d} ${month}` : `${month} ${y}`;
}

/** The heading of a month of answers. */
export function monthLabel(date: string, now = new Date()): string {
  const [y, m] = date.split("-").map(Number);
  const month = MONTHS[m - 1];
  if (!month) return "Earlier";
  return y === now.getFullYear() ? month : `${month} ${y}`;
}

const dayDiff = (d: Date, now: Date) => Math.round((new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime() - new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime()) / 86_400_000);

/** "Today, 10:37", "Yesterday, 10:37", "26 Dec, 10:37". */
export function whenText(iso: string, now = new Date()): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  const hm = timeText(iso, d);
  const by = dayDiff(d, now);
  const day = by === 0 ? "Today" : by === -1 ? "Yesterday" : `${d.getDate()} ${MONTHS[d.getMonth()].slice(0, 3)}`;
  return `${day}, ${hm}`;
}

/** "today at 10:37", "tomorrow at 10:37", "on 2 Jan at 10:37". */
export function atText(iso: string, now = new Date()): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  const by = dayDiff(d, now);
  const day = by === 0 ? "today" : by === 1 ? "tomorrow" : `on ${d.getDate()} ${MONTHS[d.getMonth()].slice(0, 3)}`;
  return `${day} at ${timeText(iso, d)}`;
}

export const titleOfBox = (b: ReviewBox) => b.summary || b.change.find((c) => c.kind === "new")?.text || b.change[0]?.text || b.id;

/** "git.md +1". */
export function fileLabel(files: string[]): string {
  if (!files.length) return "";
  const name = files[0].split("/").pop() || files[0];
  return files.length > 1 ? `${name} +${files.length - 1}` : name;
}

/** The second line of a past run. */
export function runLine(r: ReviewRun): string {
  const found = count(r.proposals, "proposal");
  if (r.result === "proposals" || r.result === "calls") return found;
  if (r.result === "failed") return "Failed";
  if (r.result === "skipped") return r.error ? `Skipped: ${r.error}` : "Skipped";
  if (r.result === "stopped") return "Stopped";
  if (r.proposals) return found;
  return r.sessionsRead ? `${count(r.sessionsRead, "session")}, nothing to change` : "Nothing to review";
}

/** The sentence at the top of a run's details. */
export function runSentence(r: ReviewRun): string {
  const waits = r.sessionsWaiting ? `${count(r.sessionsWaiting, "session")} ${r.sessionsWaiting === 1 ? "waits" : "wait"} for the next review` : "";
  const then = waits && ` ${waits}.`;
  switch (r.result) {
    case "proposals": {
      const saved = r.saved ? `${r.saved} more ${r.saved === 1 ? "is" : "are"} saved for later` : "";
      const rest = [saved, waits].filter(Boolean).join(", and ");
      return `Stopped at your limit of ${count(r.maxProposals, "proposal")}.${rest && ` ${rest}.`}`;
    }
    case "calls":
      return `Stopped at your limit of ${count(r.maxCalls, "call")}.${then}`;
    case "failed":
      return `The review failed${r.error ? `: ${r.error}` : "."}`;
    case "skipped":
      return `The review was skipped${r.error ? `: ${r.error}` : "."}`;
    case "stopped":
      return `The review was stopped.${then}`;
    default:
      if (r.proposals) return `Finished with ${count(r.proposals, "new proposal")}.${then}`;
      return r.sessionsRead ? `Read ${count(r.sessionsRead, "session")} and found nothing to change.` : "There was nothing to review.";
  }
}

/** Claude alone looks after the code and tests rules, each in a call of its own. */
const upkeepOn = (c: ReviewConfig) => c.claude.on && !!c.upkeep && c.folders.workRoots.length > 0;
export const weeklyCalls = (c: ReviewConfig) => (upkeepOn(c) ? 2 : 1);
export const monthlyCalls = (c: ReviewConfig) => (c.claude.on ? 3 : 2);
/** A brand's own numbers: `calls` reads only whether Claude is on. */
export const forBrand = (c: ReviewConfig, by: Reviewer): ReviewConfig => ({ ...c, claude: { ...c.claude, on: by === "claude" } });
/** "3", or "Claude 3, ChatGPT 2" where the brands differ. */
export function eachCalls(c: ReviewConfig, calls: (c: ReviewConfig) => number): string {
  const all = brandsOn(c).map((by) => [WHO[by].name, calls(forBrand(c, by))] as const);
  return new Set(all.map(([, n]) => n)).size > 1 ? all.map(([name, n]) => `${name} ${n}`).join(", ") : String(all[0]?.[1] ?? calls(c));
}
export function modeCalls(mode: ReviewMode, c: ReviewConfig): string {
  const n = eachCalls(c, mode === "daily" ? (x) => x.limits.dailyCalls : mode === "weekly" ? weeklyCalls : monthlyCalls);
  return n === "1" ? "1 call" : /^\d+$/.test(n) ? `up to ${n} calls` : `most calls: ${n}`;
}
/** The code it reads, when the weekly look at it is on. */
export const readsCode = (c: ReviewConfig) => (upkeepOn(c) ? "Once a week, Claude also reads the code of the project you used most." : "");
/** A month's weekly and monthly calls. */
export const extraCalls = (c: ReviewConfig) => 4 * weeklyCalls(c) + monthlyCalls(c);
