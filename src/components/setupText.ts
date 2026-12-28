// How a setup request reads. No runtime imports: the dev check loads this file alone.
import type { SetupAsk, SetupField, SetupValue } from "../types";

const raw = (v: SetupValue) => (typeof v === "string" ? v : JSON.stringify(v));

/** False for a key the published list no longer has, or one that is now another kind. */
export const fits = (f: SetupField | undefined, v: SetupValue): f is SetupField =>
  !!f && (f.kind === "bool" ? typeof v === "boolean"
    : f.kind === "number" ? typeof v === "number"
    : f.kind === "list" ? Array.isArray(v)
    : f.kind === "choice" ? !!f.options?.some((o) => o.id === v)
    : typeof v === "string");

type Names = (list: string[]) => string;
const commas: Names = (l) => l.join(", ");

export function valueText(f: SetupField | undefined, v: SetupValue, names = commas): string {
  if (!fits(f, v)) return raw(v);
  if (f.kind === "bool") return v ? "On" : "Off";
  if (f.kind === "choice") return f.options!.find((o) => o.id === v)!.name;
  if (v === "") return f.none ?? "None";
  return Array.isArray(v) ? (v.length ? names(v) : "None") : raw(v);
}

export const listDiff = (was: string[], now: string[]) => ({ added: now.filter((x) => !was.includes(x)), removed: was.filter((x) => !now.includes(x)) });

/** The one group a request touches, else the app. */
export function setupTitle(ask: SetupAsk, fields: SetupField[]) {
  const groups = new Set(fields.filter((f) => f.key in ask.changes).map((f) => f.group));
  return groups.size === 1 ? [...groups][0] : "Lydra";
}

/** As format.ts `groupKey`; this file loads alone. */
const keyOf = (v: SetupValue | undefined) => String(v ?? "").trim().toLowerCase();
const isAccount = (k: string) => k.startsWith("sync.accounts.");
const ENVIRONMENTS = "sync.environments.";

/** What the approval binds to beside the asked values: who is in each touched group and whether it shares
 *  environments, as they are now. The backend compares it (setup/sync.rs `context`). */
export function context(changes: Record<string, SetupValue>, fields: SetupField[]) {
  const accounts = fields.filter((f) => isAccount(f.key));
  const touched = new Set<string>();
  for (const [k, to] of Object.entries(changes)) {
    if (k.startsWith(ENVIRONMENTS)) touched.add(k.slice(ENVIRONMENTS.length));
    else if (isAccount(k)) [to, accounts.find((f) => f.key === k)?.value].forEach((v) => touched.add(keyOf(v)));
  }
  touched.delete("");
  const bound = fields.filter((f) => (isAccount(f.key) ? touched.has(keyOf(f.value)) : f.key.startsWith(ENVIRONMENTS) && touched.has(f.key.slice(ENVIRONMENTS.length))));
  return Object.fromEntries(bound.map((f) => [f.key, f.value]));
}

/** Who shares a group once the whole request holds. */
export interface Share {
  /** The moved account first. */
  names: string[];
  environments: boolean;
  /** No account is in a group of this name yet. */
  isNew: boolean;
}

/** One for each asked move into a group, and for each group that turns environments on. */
export function shares(changes: Record<string, SetupValue>, fields: SetupField[]) {
  const accounts = fields.filter((f) => isAccount(f.key));
  const final = (f: SetupField) => keyOf(changes[f.key] ?? f.value);
  const out: Record<string, Share> = {};
  for (const [k, to] of Object.entries(changes)) {
    const move = isAccount(k);
    if (!move && !(k.startsWith(ENVIRONMENTS) && to === true)) continue;
    const group = move ? keyOf(to) : k.slice(ENVIRONMENTS.length);
    if (!group) continue;
    const env = `${ENVIRONMENTS}${group}`;
    const members = accounts.filter((f) => final(f) === group).sort((a, b) => Number(b.key === k) - Number(a.key === k));
    out[k] = {
      names: members.map((f) => f.who ?? f.label),
      environments: (changes[env] ?? fields.find((f) => f.key === env)?.value) === true,
      isNew: !accounts.some((f) => keyOf(f.value) === group),
    };
  }
  return out;
}

const shareLine = (s: Share) => `${s.isNew ? "New group: " : ""}${s.names.join(", ")}${s.environments ? ", with environments" : ""}`;

/** A request as the owner had it on screen: with the current value of each asked key. */
export interface Read {
  ask: SetupAsk;
  seen: Record<string, SetupValue>;
  shares: Record<string, Share>;
  /** The sentence on what an approval starts. */
  will?: string;
}

/** What differs between what the owner had read and what took its place. `code`: a list of names. */
export function askSince(a: Read, b: Read, fields: SetupField[], names = commas) {
  const field = (k: string) => fields.find((f) => f.key === k);
  const text = (k: string, values: Record<string, SetupValue>) => (k in values ? valueText(field(k), values[k], names) : "Not asked");
  const differ = (k: string, x: Record<string, SetupValue>, y: Record<string, SetupValue>) => JSON.stringify(x[k]) !== JSON.stringify(y[k]);
  const keys = [...new Set([...Object.keys(a.ask.changes), ...Object.keys(b.ask.changes)])];
  const line = (k: string, label: string, was: Record<string, SetupValue>, now: Record<string, SetupValue>) =>
    ({ label, was: text(k, was), now: text(k, now), code: field(k)?.kind === "list" });
  const lines = [
    ...keys.filter((k) => differ(k, a.ask.changes, b.ask.changes))
      .map((k) => line(k, field(k)?.label ?? k, a.ask.changes, b.ask.changes)),
    ...keys.filter((k) => k in a.seen && k in b.seen && differ(k, a.seen, b.seen))
      .map((k) => line(k, `${field(k)?.label ?? k}, current value`, a.seen, b.seen)),
  ];
  for (const k of new Set([...Object.keys(a.shares), ...Object.keys(b.shares)])) {
    const [was, now] = [a, b].map((r) => (k in r.shares ? shareLine(r.shares[k]) : "Not asked"));
    if (was !== now) lines.push({ label: `${field(k)?.label ?? k}, who shares`, was, now, code: false });
  }
  if (a.ask.why !== b.ask.why) lines.push({ label: "Note", was: a.ask.why ?? "None", now: b.ask.why ?? "None", code: false });
  return lines;
}
