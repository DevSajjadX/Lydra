import "@testing-library/jest-dom/vitest";
import { vi, afterEach } from "vitest";
import { cleanup } from "@testing-library/react";

afterEach(cleanup);

// Tauri runtime APIs are not available in jsdom.
// `review` answers as on a system without Retro.
vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async (cmd: string) => (cmd === "review" ? { state: "unsupported", problem: null, version: null, time: null, nextRunAt: null, reviews: null, brands: null, older: null, data: null } : null)),
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn().mockResolvedValue(() => {}) }));

// jsdom has no ResizeObserver (the Move to menu uses one).
globalThis.ResizeObserver ??= class { observe() {} unobserve() {} disconnect() {} };

// Node 25 and later has its own localStorage, undefined without a file, and it hides jsdom's.
Object.defineProperty(globalThis, "localStorage", {
  configurable: true,
  value: (globalThis as unknown as { jsdom: { window: Window } }).jsdom.window.localStorage,
});
