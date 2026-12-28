import { useEffect } from "react";
import * as api from "./api";
import { withCommand } from "./system";

const LEVELS = [1, 1.1, 1.25, 1.5, 1.75, 2];
const KEY = "lydra.zoom";
/** The smallest page the layout still works on. A small window gets less zoom than was asked for. */
const MIN_W = 320, MIN_H = 360;

/** Command (Ctrl) plus, minus and 0 change the size of everything. The size stays for the next start. */
export function useZoom() {
  useEffect(() => {
    let want = Number(localStorage.getItem(KEY)) || 1;
    let now = 1;
    let room = 1;
    const failed = (e: unknown) => console.error("zoom:", e);
    const apply = () => {
      const z = Math.max(1, Math.min(want, room));
      if (z === now) return;
      now = z;
      // App.css keeps the room of the macOS window buttons, which do not grow, with it.
      api.setZoom(z).then(() => document.documentElement.style.setProperty("--zoom", String(z)), failed);
    };
    const measure = () => void api.windowSize().then(({ width, height }) => {
      room = Math.floor(Math.min(width / MIN_W, height / MIN_H) * 20) / 20;
      apply();
    }, failed);
    const key = (e: KeyboardEvent) => {
      if (!withCommand(e) || e.altKey) return;
      if (e.key === "+" || e.key === "=") want = LEVELS.find((l) => l > now) ?? want;
      else if (e.key === "-") want = LEVELS.filter((l) => l < now).pop() ?? 1;
      else if (e.key === "0") want = 1;
      else return;
      e.preventDefault();
      localStorage.setItem(KEY, String(want));
      apply();
    };
    measure();
    window.addEventListener("resize", measure);
    window.addEventListener("keydown", key);
    return () => {
      window.removeEventListener("resize", measure);
      window.removeEventListener("keydown", key);
    };
  }, []);
}
