// The built-in tools' state. Read while something shows it.
import { useCallback, useEffect, useRef, useState } from "react";
import * as api from "./api";
import type { ToolsView } from "./types";

/** `installed`: reads Retro again when its install ends, before this view says so. */
export function useTools(open: boolean, installed: () => Promise<unknown>) {
  const [view, setView] = useState<ToolsView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const latest = useRef(0);
  const waited = useRef(false);
  const refresh = useCallback(async () => {
    const mine = ++latest.current;
    try {
      const v = await api.tools<ToolsView>({ op: "view" });
      if (mine !== latest.current || !v) return;
      if (waited.current && !v.retro?.wanted) await installed();
      waited.current = !!v.retro?.wanted;
      if (mine !== latest.current) return;
      setView(v);
      setError(null);
    } catch (e) {
      if (mine === latest.current) setError(String(e));
    }
  }, [installed]);
  const [checkError, setCheckError] = useState<string | null>(null);
  const check = useCallback(async () => {
    setCheckError(null);
    await api.tools({ op: "check" }).catch((e) => setCheckError(String(e)));
    await refresh();
  }, [refresh]);
  const busy = [view?.band, view?.retro].some((t) => t?.working || t?.wanted);
  useEffect(() => {
    if (!open) return;
    void refresh();
    const t = setInterval(() => void refresh(), busy ? 2000 : 10_000);
    return () => clearInterval(t);
  }, [open, busy, refresh]);
  const clearCheck = useCallback(() => setCheckError(null), []);
  return { view, error, refresh, check, checkError, clearCheck };
}
export type Tools = ReturnType<typeof useTools>;
