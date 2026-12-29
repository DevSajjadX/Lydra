// The details of the next review and of a past run, with Preview next review, Run now and Stop.
import { useState } from "react";
import type { ReviewConfig, ReviewData, ReviewMode, ReviewPreview, ReviewPreviews, Reviewer, ReviewRun } from "../types";
import { Fact, PlaceLink } from "./Facts";
import { ClockIcon, RunningIcon } from "./icons";
import { Mark, ModeMark, Plain, RunMark } from "./Marks";
import { Btn, Section, useAct, useReturnFocus, type ReviewActions } from "./ReviewParts";
import { atText, BRANDS, brandsOn, count, dayLabel, forBrand, MODE, modeCalls, modelLabel, monthlyCalls, named, runSentence, weeklyCalls, WHO } from "./reviewText";
import { Pane } from "./TwoPane";

/** One brand's part of a preview. `who`: its name, when both are shown. */
function Preview({ p, who, by, config }: { p: ReviewPreview; who: string; by: Reviewer; config: ReviewConfig }) {
  const mine = forBrand(config, by);
  const more = (n: number) => (n === 1 ? "1 more call" : `Up to ${n} more calls`);
  const of = (title: string) => (who ? `${who}: ${title.toLowerCase()}` : title);
  return (
    <>
      <Section title={of("Next review would")}>
        <div className="box facts">
          <Fact name="Read">{count(p.sessions.length, "session")}</Fact>
          <Fact name="Daily calls">{p.calls} of {p.maxCalls}</Fact>
          <Fact name="Leave waiting">{count(p.waitingAfter, "session")}</Fact>
          <Fact name="Rank again">{count(p.saved, "saved proposal")}</Fact>
          {p.modesDue.includes("weekly") && <Fact name="Weekly review">{more(weeklyCalls(mine))}</Fact>}
          {p.modesDue.includes("monthly") && <Fact name="Monthly review">{more(monthlyCalls(mine))}</Fact>}
          {p.modesDue.includes("monthly") && <Fact name="Check for conflicts">{count(p.ruleFiles, "rule file")}</Fact>}
        </div>
      </Section>
      {p.sessions.length > 0 && (
        <Section title={of("Sessions")}>
          <div className="box">{p.sessions.map((s, i) => <p key={i}>{s.title} <span className="dim">· {s.project} · {dayLabel(s.date)}</span></p>)}</div>
        </Section>
      )}
      {p.skipped.length > 0 && (
        <Section title={of("Skipped")}>
          <div className="box">{p.skipped.map((s, i) => <p key={i}>{s.title} <span className="dim">· {s.reason}</span></p>)}</div>
        </Section>
      )}
    </>
  );
}

function Previews({ p, config }: { p: ReviewPreviews; config: ReviewConfig }) {
  const shown = BRANDS.filter((by) => p[by]);
  return (
    <>
      <p>This preview made no {named(shown, " or ")} calls.</p>
      {shown.map((by) => {
        const one = p[by]!;
        return "error" in one ? (
          <Section key={by} title={shown.length > 1 ? `${WHO[by].name}: next review would` : "Next review would"}>
            <p className="hot-text" role="alert">{one.error}</p>
          </Section>
        ) : <Preview key={by} by={by} config={config} p={one} who={shown.length > 1 ? WHO[by].name : ""} />;
      })}
    </>
  );
}

/** The next review looked at without a model call. */
export interface Look {
  preview: ReviewPreviews | "loading" | null;
  error: string | null;
}

interface Props extends ReviewActions {
  data: ReviewData;
  /** The past run shown; absent: the next review, or the one that runs. */
  run?: ReviewRun;
  nextRunAt: string | null;
  /** Off, disabled or read only: nothing can be started or stopped. */
  canRun: boolean;
  readOnly: boolean;
  look: Look;
  onLook: () => void;
  onProposals: () => void;
  onLimits: () => void;
}

export function RunDetails({ data, run, nextRunAt, canRun, readOnly, look, onLook, onProposals, onLimits, ...actions }: Props) {
  const [choosing, setChoosing] = useState(false);
  const [mode, setMode] = useState<ReviewMode>("daily");
  const act = useAct(actions);
  const running = data.running;
  const both = brandsOn(data.config).length > 1;
  useReturnFocus(choosing ? "run" : null);

  // A past run shows its own result only: the preview belongs to the next review.
  const preview = run ? null : look.preview;
  const error = act.error ?? (run ? null : look.error);
  const action = readOnly ? undefined : choosing ? (
    <>
      <Btn key="cancel" kind="aside" data-cancel="confirm" autoFocus onClick={() => setChoosing(false)}>Cancel</Btn>
      <Btn key="start" kind="primary" busy={act.busy === "run"} onClick={() => void act.run({ op: "run", mode }, `${MODE[mode]} review started.`).then(() => setChoosing(false))}>Start {MODE[mode].toLowerCase()} review</Btn>
    </>
  ) : (
    <>
      <Btn key="preview" kind="aside" busy={preview === "loading"} onClick={onLook}>Preview next review</Btn>
      {running ? <Btn key="stop" kind="primary" busy={act.busy === "stop"} onClick={() => void act.run({ op: "stop" }, "Review stopped.")}>{run ? "Stop current review" : "Stop"}</Btn>
        : canRun && <Btn key="run" kind="primary" data-opens="run" onClick={() => setChoosing(true)}>Run now…</Btn>}
    </>
  );
  const note = choosing ? (
    <>
      {both && <p>Runs Claude, then ChatGPT. The calls count for each.</p>}
      <div className="seg review-modes" role="radiogroup" aria-label="Review">
        {(["daily", "weekly", "monthly"] as const).map((m) => (
          <label key={m}><input type="radio" name="review-mode" checked={mode === m} onChange={() => setMode(m)} /> {MODE[m]}, {modeCalls(m, data.config)}</label>
        ))}
      </div>
      {error && <p className="hot-text" role="alert">{error}</p>}
    </>
  ) : error ? <p className="hot-text" role="alert">{error}</p> : undefined;

  return (
    <Pane arm={`${choosing}/${!!running}`} note={note} action={action}>
      <div className="details">
        {preview === "loading" ? <p className="dim" role="status">Checking the sessions…</p>
          : preview ? <Previews p={preview} config={data.config} />
          : run ? (
            <>
              <p className="marks"><RunMark r={run} /><ModeMark mode={run.mode} />{both && <Plain>{WHO[run.by].name}</Plain>}</p>
              <p>{runSentence(run)}</p>
              <Section title="Result">
                <div className="box facts">
                  {run.model && <Fact name="Model">{modelLabel(run.by, run.model)}</Fact>}
                  <Fact name={`${WHO[run.by].name} calls`}>{run.calls} of {run.maxCalls}</Fact>
                  <Fact name="New proposals">{run.proposals} of {run.maxProposals}</Fact>
                  <Fact name="Saved for later">{run.saved || "None"}</Fact>
                  <Fact name="Sessions read">{run.sessionsRead}</Fact>
                  <Fact name="Sessions waiting">{run.sessionsWaiting}</Fact>
                </div>
              </Section>
              <div className="acts">
                {(run.proposals > 0 || run.saved > 0) && <PlaceLink onClick={onProposals}>Show proposals</PlaceLink>}
                <PlaceLink onClick={onLimits}>Change limits</PlaceLink>
              </div>
              {run.log.length > 0 && (
                <Section title="Log">
                  <div className="run-box mono">{run.log.map((l, i) => <span key={i}>{l}</span>)}</div>
                </Section>
              )}
            </>
          ) : running ? (
            <>
              <p className="marks" role="status"><Mark tone="blue" icon={<RunningIcon />}>{`Started ${atText(running.startedAt)}`}</Mark><ModeMark mode={running.mode} />{both && <Plain>{WHO[running.by].name}</Plain>}</p>
              {both && running.by === "claude" && (
                <div className="box facts">
                  <Fact name="Next">ChatGPT sessions</Fact>
                  <Fact name="Stop">Ends both</Fact>
                </div>
              )}
            </>
          ) : (
            <>
              <p className="marks">{canRun && nextRunAt ? <Mark tone="violet" icon={<ClockIcon />}>{`Runs ${atText(nextRunAt)}`}</Mark> : <Mark tone="dim" icon={<ClockIcon />}>{canRun ? "Not planned yet" : "No review runs now"}</Mark>}</p>
              <div className="box facts">
                {brandsOn(data.config).map((by) => <Fact key={by} name={both ? `${WHO[by].name} sessions waiting` : "Sessions waiting"}>{data.runs.find((r) => r.by === by)?.sessionsWaiting ?? 0}</Fact>)}
              </div>
            </>
          )}
      </div>
    </Pane>
  );
}
