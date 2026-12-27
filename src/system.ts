// The words and keys that differ by system. The user agent knows the system before the settings arrive.
export const LINUX = /Linux/.test(navigator.userAgent);
export const WINDOWS = /Windows/.test(navigator.userAgent);
export const MAC = !LINUX && !WINDOWS;

/** In a sentence. `ThisComputer` is the name of the machine in lists. */
export const thisComputer = MAC ? "this Mac" : "this computer";
export const ThisComputer = MAC ? "This Mac" : "This computer";

/** Command on a Mac, Ctrl elsewhere: the key itself, and how a tooltip names it. */
export const withCommand = (e: { metaKey: boolean; ctrlKey: boolean }) => (MAC ? e.metaKey && !e.ctrlKey : e.ctrlKey);
export const shortcut = (key: string) => (MAC ? `⌘${key === "Backspace" ? "⌫" : key}` : `Ctrl+${key}`);
