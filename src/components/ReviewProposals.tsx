// The details of one proposal (waiting or saved) and of one answered proposal.
import { useEffect, useState } from "react";
import type { ReviewAnswered, ReviewBox } from "../types";
import { claimText, cmdText } from "../hub";
import { CmdText } from "./CmdText";
import { passDirty, useDirty } from "./Discard";
import { Fact, Fold } from "./Facts";
import { Btn, Section, useAct, useReturnFocus, type ReviewActions } from "./ReviewParts";
import { dayLabel, LEVEL, LEVEL_MEANS, MODE, titleOfBox, WHO } from "./reviewText";
import { Pane } from "./TwoPane";

/** A heading of this length can be cut at its two lines, so the details repeat it in full. */
const LONG_TITLE = 60;
/** The text of a proposal comes from a model that read sessions: hidden characters show before it is applied. */
const Files = ({ list }: { list: string[] }) => <>{list.map((f, i) => <span key={i}>{i > 0 && ", "}<CmdText text={cmdText([f], /^[A-Za-z0-9_@%+=:,./~-]+$/)} /></span>)}</>;

const CHANGE_LABEL = { text: "Change", old: "Old text", new: "New text", quote: "Quote" } as const;

function Body({ box, brand, waiting = false }: { box: ReviewBox; brand: boolean; waiting?: boolean }) {
  return (
    <>
      {box.edits.length > 0 && (
        <Section title="Your edits">
          <div className="box">{box.edits.map((e, i) => <p key={i} dir="auto">{claimText(e)}</p>)}</div>
          {waiting && <p className="dim small">Apply follows your words over the text below.</p>}
        </Section>
      )}
      {box.change.length > 0 && (
        <Section title="Change">
          <div className="box">
            <dl className="kv diff">
              {box.change.map((c, i) => (
                <div key={i} className="review-part">
                  <dt>{CHANGE_LABEL[c.kind]}</dt>
                  <dd dir="auto"><span className={c.kind === "old" ? "was" : "now"}>{claimText(c.text)}</span></dd>
                </div>
              ))}
            </dl>
          </div>
        </Section>
      )}
      {box.where.length > 0 && (
        <Section title="Where">
          <div className="box">{box.where.map((w, i) => <p key={i} className="mono cmd"><CmdText text={claimText(w)} /></p>)}</div>
        </Section>
      )}
      {box.why.length > 0 && <Section title="Why">{box.why.map((w, i) => <p key={i} dir="auto">{claimText(w)}</p>)}</Section>}
      <Section title="About">
        <div className="box facts">
          <Fact name="Level">{LEVEL[box.level]}: {LEVEL_MEANS[box.level].toLowerCase()}</Fact>
          {brand && <Fact name="Sessions">{WHO[box.by].name}</Fact>}
          {box.mode && <Fact name="Found by">{box.mode === "notes" ? "Monthly review, notes" : `${MODE[box.mode]} review`}</Fact>}
          {box.date && <Fact name="Found on">{dayLabel(box.date)}</Fact>}
        </div>
      </Section>
    </>
  );
}

/** `brand`: the list holds both, so the details name it too. */
export function Proposal({ box, brand, readOnly, ...actions }: ReviewActions & { box: ReviewBox; brand: boolean; readOnly: boolean }) {
  const { by } = box;
  const [mode, setMode] = useState<"apply" | "edit" | "dismiss" | null>(null);
  const [words, setWords] = useState("");
  // Around the pinned Cancel too, so Escape asks before it drops the text.
  const form = useDirty<HTMLDivElement>(mode === "edit" && !!words.trim());
  const act = useAct(actions);
  useReturnFocus(mode);
  const applying = box.apply?.state === "applying" || act.busy === "apply";
  const failed = box.apply?.state === "failed" ? box.apply : null;
  const title = titleOfBox(box);
  useEffect(() => {
    if (applying) setMode(null);
  }, [applying]);

  const saveEdit = async () => {
    if (!words.trim()) return;
    if (await act.run({ op: "note", id: box.id, by, words: words.trim() }, "Edit saved.")) return;
    passDirty(() => { setMode(null); setWords(""); });
  };
  const apply = () => void act.run({ op: "apply", id: box.id, by }, `Applying: ${title}`);

  const action = readOnly ? undefined : mode === "apply" ? (
    <>
      <Btn key="cancel" kind="aside" data-cancel="confirm" autoFocus onClick={() => setMode(null)}>Cancel</Btn>
      <Btn key="confirm" kind="primary" busy={!!act.busy} onClick={() => { setMode(null); apply(); }}>Apply with {WHO[by].name}</Btn>
    </>
  ) : mode === "dismiss" ? (
    <>
      <Btn key="cancel" kind="aside" data-cancel="confirm" autoFocus onClick={() => setMode(null)}>Cancel</Btn>
      <Btn key="confirm" kind="danger" busy={!!act.busy} onClick={() => void act.run({ op: "drop", id: box.id, by }, `Dismissed: ${title}`).then(() => setMode(null))}>Dismiss proposal</Btn>
    </>
  ) : mode === "edit" ? (
    <>
      <Btn key="cancel-edit" kind="aside" data-cancel="form" onClick={() => passDirty(() => { setMode(null); setWords(""); })}>Cancel</Btn>
      <Btn key="save" kind="primary" busy={act.busy === "note"} off={!words.trim()} onClick={() => void saveEdit()}>Save edit</Btn>
    </>
  ) : (
    <>
      <Btn key="dismiss" kind="aside" data-opens="dismiss" off={applying || !!act.busy} onClick={() => setMode("dismiss")}>Dismiss…</Btn>
      <Btn key="edit" kind="aside" data-opens="edit" off={applying || !!act.busy} onClick={() => setMode("edit")}>Edit</Btn>
      {!box.cannotApply && (
        <Btn key="apply" kind="primary" data-opens="apply" busy={applying} onClick={() => setMode("apply")}>{applying ? "Applying…" : failed ? "Try again" : "Apply…"}</Btn>
      )}
    </>
  );
  const note = mode === "apply" ? (
    <p>This starts one {WHO[by].name} run on your plan. It may change only <Files list={box.files} />. Lydra keeps a copy first, so you can undo it.</p>
  ) : mode === "dismiss" ? (
    <p>You can't bring a dismissed proposal back.</p>
  ) : act.error ? (
    <p className="hot-text" role="alert">{act.error}</p>
  ) : failed ? (
    <p className="hot-text" role="alert">Could not apply: {failed.error ?? "no reason was given."}</p>
  ) : undefined;

  return (
    <div ref={form} className="pane-form">
    <Pane arm={`${box.id}/${mode}/${applying}`} note={note} action={action}>
      <div className="details">
        {/* The heading clamps at two lines: a long title stands here in full. */}
        {title.length > LONG_TITLE && <p><b>{title}</b></p>}
        {readOnly && <p className="dim">Read only until you move it to Lydra.</p>}
        {box.cannotApply && !readOnly && <p className="warn-text">{box.cannotApply} You can still edit or dismiss it.</p>}
        {mode === "edit" && (
          <form className="field" onSubmit={(e) => { e.preventDefault(); void saveEdit(); }}>
            <label htmlFor="review-edit">What should change?</label>
            <textarea id="review-edit" rows={3} autoFocus dir="auto" aria-describedby="review-edit-hint" value={words} onChange={(e) => setWords(e.target.value)} />
            <span id="review-edit-hint" className="hint">Apply follows your words over the text below.</span>
          </form>
        )}
        <Body box={box} brand={brand} waiting />
      </div>
    </Pane>
    </div>
  );
}

function Diff({ diff }: { diff: string }) {
  return (
    <Section title="File changes">
      <div className="run-box mono">
        <Fold lines={40}>
        {diff.replace(/\n$/, "").split("\n").map((line, i) => {
          // The two header lines of a file start with three marks and a space.
          const head = /^(\+\+\+|---) /.test(line);
          const kind = head ? undefined : line[0] === "+" ? "add" : line[0] === "-" ? "del" : undefined;
          return <span key={i} className={kind && `diff-${kind}`}>{kind && <span className="sr-only">{kind === "add" ? "Added: " : "Removed: "}</span>}{line}</span>;
        })}
        </Fold>
      </div>
    </Section>
  );
}

const OUTCOME = { applied: "Applied", dropped: "Dismissed", undone: "Undone" } as const;
export const outcomeText = (a: ReviewAnswered) => OUTCOME[a.outcome];

export function Answered({ item, brand, readOnly, ...actions }: ReviewActions & { item: ReviewAnswered; brand: boolean; readOnly: boolean }) {
  const [confirm, setConfirm] = useState<"undo" | null>(null);
  const act = useAct(actions);
  useReturnFocus(confirm);
  const can = item.cannotUndo === null && !readOnly;
  return (
    <Pane arm={`${item.id}/${item.outcome}/${confirm}`}
      note={act.error ? <p className="hot-text" role="alert">{act.error}</p> : can && confirm ? <p>This takes back only this change in <Files list={item.files} />. Later changes stay.</p> : undefined}
      action={!can ? undefined : confirm ? (
        <>
          <Btn key="cancel" kind="aside" data-cancel="confirm" autoFocus onClick={() => setConfirm(null)}>Cancel</Btn>
          <Btn key="confirm" kind="primary" busy={!!act.busy} onClick={() => void act.run({ op: "undo", id: item.id, by: item.by }, `Undone: ${titleOfBox(item)}`).then(() => setConfirm(null))}>Undo change</Btn>
        </>
      ) : <Btn key="undo" data-opens="undo" busy={act.busy === "undo"} onClick={() => setConfirm("undo")}>Undo</Btn>}>
      <div className="details">
        {titleOfBox(item).length > LONG_TITLE && <p><b>{titleOfBox(item)}</b></p>}
        <p>{OUTCOME[item.outcome]} on {dayLabel(item.at)}.{item.outcome === "applied" && item.diff ? " Lydra kept a copy of the old file." : item.outcome === "undone" && item.diff ? " These changes are no longer in the file." : ""}</p>
        {item.words && item.words !== "applied in Lydra" && item.words !== "dismissed in Lydra" && item.words !== "undone in Lydra" && <p className="dim">{item.words}</p>}
        {item.cannotUndo && item.outcome === "applied" && <p className="dim">{item.cannotUndo}</p>}
        {item.diff && <Diff diff={item.diff} />}
        <Body box={item} brand={brand} />
      </div>
    </Pane>
  );
}
