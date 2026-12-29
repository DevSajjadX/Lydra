// Parts Retro's views share: an action against the backend, a button, and a field saved on blur.
import { useEffect, useId, useRef, useState, type ComponentProps, type ReactNode } from "react";
import * as api from "../api";
import type { ReviewOp } from "../types";

export interface ReviewActions {
  refresh: () => Promise<unknown>;
  /** Read out by the window's live region. */
  say: (text: string) => void;
}

/** Settings are sent one after another, in the order they were made. */
let sets: Promise<unknown> = Promise.resolve();

/** One action at a time, settings queued: what runs, and why the last one failed. A success reads the view again at once. */
export function useAct({ refresh, say }: ReviewActions) {
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const running = useRef(false);
  /** Resolves with the error, or null. */
  const send = async (op: ReviewOp, said?: string): Promise<string | null> => {
    try {
      await api.review(op);
      await refresh();
      if (said) say(said);
      return null;
    } catch (e) {
      setError(String(e));
      await refresh();
      return String(e);
    }
  };
  const run = async (op: ReviewOp, said?: string): Promise<string | null> => {
    if (op.op === "set" || op.op === "review") {
      setError(null);
      const mine = sets.then(() => send(op, said));
      sets = mine;
      return mine;
    }
    if (running.current) return "Another change is being saved.";
    running.current = true;
    setBusy(op.op);
    setError(null);
    try {
      return await send(op, said);
    } finally {
      running.current = false;
      setBusy(null);
    }
  };
  return { busy, error, run };
}

/** A confirm or form that closed gives the focus back to the button that opened it. */
export function useReturnFocus(open: string | null) {
  const was = useRef<string | null>(null);
  useEffect(() => {
    if (!open && was.current) document.querySelector<HTMLElement>(`[data-opens="${was.current}"]`)?.focus();
    was.current = open;
  }, [open]);
}

/** `busy` and `off` keep the focus on a button that cannot act for now. */
export function Btn({ kind = "", busy, off, onClick, children, ...rest }: Omit<ComponentProps<"button">, "onClick"> & { kind?: string; busy?: boolean; off?: boolean; onClick?: () => void; children: ReactNode }) {
  return (
    <button type="button" className={`btn ${kind}`} aria-disabled={busy || off || undefined} data-busy={busy || undefined}
      onClick={() => { if (!busy && !off) onClick?.(); }} {...rest}>{children}</button>
  );
}

export const Section = ({ title, children }: { title: string; children: ReactNode }) => (
  <section aria-label={title}>
    <h3>{title}</h3>
    {children}
  </section>
);

/** A number or time, saved on blur or Enter. A refused text stays in the field with the reason under the row. */
export function SavedField({ name, value, type, check, save }: {
  name: string;
  value: string;
  type: "number" | "time";
  check: (text: string) => string | null;
  /** Resolves with why it was not saved, or null. */
  save: (text: string) => Promise<string | null>;
}) {
  const [draft, setDraft] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const errorId = useId();
  const commit = async () => {
    if (draft === null) return;
    const bad = check(draft);
    if (bad) return setError(bad);
    if (draft === value) {
      setDraft(null);
      return setError(null);
    }
    const failed = await save(draft);
    setError(failed);
    if (!failed) setDraft((d) => (d === draft ? null : d));
  };
  return (
    <>
      <input className={type === "number" ? "num" : undefined} type={type} aria-label={name} aria-invalid={!!error || undefined} aria-describedby={error ? errorId : undefined} value={draft ?? value}
        onChange={(e) => { setDraft(e.target.value); setError(null); }} onBlur={() => void commit()}
        onKeyDown={(e) => { if (e.key === "Enter") { e.preventDefault(); void commit(); } }} />
      {error && <span id={errorId} className="result bad" role="alert">{error}</span>}
    </>
  );
}

export const range = ([min, max]: [number, number]) => (text: string) => {
  const n = Number(text);
  return Number.isInteger(n) && n >= min && n <= max ? null : `Use a whole number from ${min} to ${max}.`;
};
