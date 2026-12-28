import { getVersion } from "@tauri-apps/api/app";
import { useEffect, useState, type ReactNode } from "react";
import choices from "../choices.json";
import type { UpdatePhase } from "../update";
import type { LogTimeFormat, Settings as S, SettingsPatch } from "../types";
import { ChevronRightIcon } from "./icons";
import TrayIconPicker from "./TrayIconPicker";
import { about, other, type Failure } from "../useHub";
import { useSettled, useStill } from "./useSettled";
import { useShown } from "./Views";

/** The update state App owns; Settings only renders it. */
export interface Updater {
  phase: UpdatePhase | null;
  version: string | null;
  progress: number;
  /** The install runs. */
  restarting?: boolean;
  /** Resolves true when a release is known. Rejects when the check failed. */
  check: () => Promise<boolean>;
  /** Download if needed, then install and restart. */
  installNow: () => void;
  /** Why the last install did not happen. `quiet`: read out already. */
  failed?: { text: string; quiet: boolean };
}

interface Props {
  settings: S;
  os: string;
  /** Sync is on for this OS. */
  syncEnabled: boolean;
  /** At least one sync group has 2 or more accounts. */
  syncActive: boolean;
  /** False in a development build: Open at login cannot work there. */
  loginAvailable: boolean;
  onChange: (patch: SettingsPatch) => Promise<S>;
  updater: Updater;
  /** The Tools group. */
  tools: ReactNode;
  onAccounts: () => void;
  /** Opens "Agents and command line". */
  onAgents: () => void;
  /** A save that fails after this page was left goes to the line of late failures. */
  tell: (here: { readonly current: boolean }, f: Failure) => void;
  untell: (gone: (f: Failure) => boolean) => void;
}

const WORDS = choices.words;
const LABELS = choices.settings;
const LOG_TIMES = Object.entries(choices.logTimes) as [LogTimeFormat, string][];

const INTERVALS: ReadonlyArray<readonly [number, string]> = Object.entries(choices.syncSeconds).map(([n, label]) => [Number(n), label]);

/** The newest save of each setting, also across a page that was left and opened again. */
const seqs: Partial<Record<keyof SettingsPatch, number>> = {};

const Group = ({ title, children }: { title: string; children: ReactNode }) => (
  <section className="settings-group" aria-label={title}>
    <h2 className="group-h">{title}</h2>
    <div className="box">{children}</div>
  </section>
);

/**
 * The one button of the Updates row: it stays mounted, so it keeps the focus. Once it installs, a press meant for
 * "Check for updates" is ignored for a moment.
 */
function UpdateButton({ label, busy, install, onPress }: { label: string; busy: boolean; install: boolean; onPress: () => void }) {
  const [ref, still] = useStill();
  const settled = useSettled(String(install));
  return (
    <button ref={ref} type="button" className={`btn${install ? " primary" : ""}`} aria-disabled={busy || undefined} data-busy={busy || undefined}
      onClick={(e) => {
        const ok = [still(e), settled(e)].every(Boolean);
        if (!busy && (!install || ok)) onPress();
      }}>
      {label}
    </button>
  );
}

export default function Settings({ settings, os, syncEnabled, syncActive, loginAvailable, onChange, updater, tools, onAccounts, onAgents, tell, untell }: Props) {
  /** Values being saved show at once; the saved one comes back through `settings`. */
  const [pending, setPending] = useState<SettingsPatch>({});
  const [errors, setErrors] = useState<Partial<Record<keyof SettingsPatch, string>>>({});
  const onScreen = useShown();
  const s = { ...settings, ...pending };

  const [appVersion, setAppVersion] = useState<string | null>(null);
  const [checkResult, setCheckResult] = useState<"idle" | "checking" | "up-to-date" | "error">("idle");
  useEffect(() => {
    getVersion().then(setAppVersion, () => {});
  }, []);

  const checkUpdate = async () => {
    if (checkResult === "checking") return;
    setCheckResult("checking");
    try {
      setCheckResult((await updater.check()) ? "idle" : "up-to-date");
    } catch {
      setCheckResult("error");
    }
  };

  const names: Record<keyof SettingsPatch, string> = {
    showInDock: LABELS.showInDock.label, openAtLogin: LABELS.openAtLogin.label, trayIcon: os === "macos" ? LABELS.trayIcon.mac : LABELS.trayIcon.other,
    syncIntervalSecs: LABELS.syncInterval.label, autoUpdate: LABELS.autoUpdate.label, logTimeFormat: LABELS.logTimeFormat.label,
  };
  const save = (key: keyof SettingsPatch, patch: SettingsPatch) => {
    const n = (seqs[key] = (seqs[key] ?? 0) + 1);
    const id = `setting ${key}`;
    setPending((p) => ({ ...p, ...patch }));
    setErrors((e) => ({ ...e, [key]: undefined }));
    // A newer choice of the same setting keeps showing until its own save ends, and its result is the one told.
    const done = (then: () => void) => {
      if (seqs[key] !== n) return;
      setPending(({ [key]: _gone, ...rest }) => rest);
      then();
    };
    onChange(patch).then(
      () => done(() => untell(about(id))),
      (e) => done(() => {
        setErrors((x) => ({ ...x, [key]: String(e) }));
        tell(onScreen, other(id, `Could not save ${names[key]}: ${e}`));
      }),
    );
  };
  const failed = (key: keyof SettingsPatch) => errors[key] && <p id={`${key}-err`} className="result bad" role="alert">Could not save: {errors[key]}</p>;

  /** The hint and the save error that a control shows. */
  const says = (key: keyof SettingsPatch, hint = true) => [hint && `${key}-hint`, errors[key] && `${key}-err`].filter(Boolean).join(" ") || undefined;

  const toggle = (id: string, title: string, hint: string, key: "showInDock" | "openAtLogin" | "autoUpdate", disabled = false) => (
    <div className="row">
      <div className="text">
        <label htmlFor={id}>{title}</label>
        <span id={`${key}-hint`} className="hint">{hint}</span>
      </div>
      <input id={id} type="checkbox" role="switch" aria-describedby={says(key)} checked={s[key]} disabled={disabled} onChange={(e) => save(key, { [key]: e.target.checked })} />
      {failed(key)}
    </div>
  );

  const known = INTERVALS.some(([n]) => n === s.syncIntervalSecs);
  const options = known ? INTERVALS : [...INTERVALS, [s.syncIntervalSecs, WORDS.seconds.replace("{n}", String(s.syncIntervalSecs))] as const];
  const found = updater.phase !== null && !!updater.version;
  const downloading = updater.phase === "downloading";
  const ready = updater.phase === "ready";
  const updateLabel = downloading ? `Downloading… ${updater.progress}%`
    : found ? (updater.restarting ? "Restarting…" : ready ? "Restart to update" : "Install and restart")
    : checkResult === "checking" ? "Checking…" : checkResult === "error" ? "Try again" : "Check for updates";

  return (
    <div className="settings">
      <Group title="General">
        {os === "macos" && toggle("dock", LABELS.showInDock.label, LABELS.showInDock.help, "showInDock")}
        {toggle(
          "login",
          LABELS.openAtLogin.label,
          loginAvailable ? LABELS.openAtLogin.help.replace("{place}", os === "macos" ? "menu bar" : "tray") : LABELS.openAtLogin.unavailable,
          "openAtLogin",
          !loginAvailable,
        )}
        <div className="row">
          <div className="text">
            <label htmlFor="log-times">{LABELS.logTimeFormat.label}</label>
            <span id="logTimeFormat-hint" className="hint">{LABELS.logTimeFormat.help}</span>
          </div>
          <select id="log-times" aria-describedby={says("logTimeFormat")} value={s.logTimeFormat} onChange={(e) => save("logTimeFormat", { logTimeFormat: e.target.value as LogTimeFormat })}>
            {LOG_TIMES.map(([v, label]) => (
              <option key={v} value={v}>{label}</option>
            ))}
          </select>
          {failed("logTimeFormat")}
        </div>
      </Group>
      <Group title={os === "macos" ? "Menu bar and sync" : "Tray and sync"}>
        <TrayIconPicker label={os === "macos" ? LABELS.trayIcon.mac : LABELS.trayIcon.other} value={s.trayIcon} onPick={(v) => save("trayIcon", { trayIcon: v })} />
        {failed("trayIcon")}
        <div className="row">
          <div className="text">
            <label htmlFor="interval">{LABELS.syncInterval.label}</label>
            {!syncEnabled ? (
              <span id="syncIntervalSecs-hint" className="hint">{WORDS.syncOff}</span>
            ) : (
              !syncActive && <span id="syncIntervalSecs-hint" className="hint">Put 2 accounts in a group to sync.</span>
            )}
          </div>
          <span className="acts">
            {syncEnabled && !syncActive && <button type="button" className="btn" onClick={onAccounts}>Open Accounts</button>}
            <select
              id="interval"
              aria-describedby={says("syncIntervalSecs", !syncEnabled || !syncActive)}
              disabled={!syncEnabled || !syncActive}
              value={String(s.syncIntervalSecs)}
              onChange={(e) => save("syncIntervalSecs", { syncIntervalSecs: Number(e.target.value) })}
            >
              {options.map(([n, label]) => (
                <option key={n} value={String(n)}>{label}</option>
              ))}
            </select>
          </span>
          {failed("syncIntervalSecs")}
        </div>
      </Group>
      <Group title="Updates">
        <div className="row">
          <span>Lydra{appVersion && ` v${appVersion}`}</span>
          <span className="update-actions">
            {updater.phase === null && checkResult === "up-to-date" && <span className="hint" role="status">Up to date</span>}
            {found && !downloading && <span className="hint">v{updater.version} {ready ? "ready" : "available"}</span>}
            <UpdateButton key="update" label={updateLabel} install={found || downloading}
              busy={downloading || (found ? !!updater.restarting : checkResult === "checking")}
              onPress={found ? updater.installNow : () => void checkUpdate()} />
          </span>
          {/* Said once at each end, never the percent. */}
          <span className="sr-only" role="status">{downloading ? `Downloading v${updater.version}.` : ready ? `v${updater.version} is ready.` : ""}</span>
          {updater.phase === null && checkResult === "error" && <p className="result bad" role="alert">Couldn't check for updates. Check your connection, then try again.</p>}
          {updater.failed && <p className="result bad" role={updater.failed.quiet ? undefined : "alert"}>{updater.failed.text}</p>}
        </div>
        {toggle("updates", LABELS.autoUpdate.label, LABELS.autoUpdate.help, "autoUpdate")}
      </Group>
      {tools}
      <section className="settings-group" aria-label="Agents and command line">
        <div className="box">
          <button type="button" className="row nav" data-row-id="cli" onClick={onAgents}>
            <span className="text"><span>Agents and command line</span><span className="hint">Install the lydra command and connect agent apps.</span></span>
            <ChevronRightIcon />
          </button>
        </div>
      </section>
    </div>
  );
}
