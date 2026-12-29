// The details of one proposal (waiting or saved) and of one answered proposal.
import { Fragment, useEffect, useState, type ReactNode } from "react";
import type { ReviewAnswered, ReviewBox } from "../types";
import { claimText, cmdText } from "../hub";
import { CmdText } from "./CmdText";
import { passDirty, useDirty } from "./Discard";
import { Fold } from "./Facts";
import { FailedIcon, FileIcon, RunningIcon } from "./icons";
import { LevelMark, Mark, ModeMark, OUTCOME, outcomeOf, Plain, Rich } from "./Marks";
import { Btn, Section, useAct, useReturnFocus, type ReviewActions } from "./ReviewParts";
import { count, dayLabel, LEVEL, LEVEL_MEANS, titleOfBox, WHO } from "./reviewText";
import { Pane } from "./TwoPane";

/** The text of a proposal comes from a model that read sessions: hidden characters show before it is applied. */
const Files = ({ list }: { list: string[] }) => <>{list.map((f, i) => <span key={i}>{i > 0 && ", "}<CmdText text={cmdText([f], /^[A-Za-z0-9_@%+=:,./~-]+$/)} /></span>)}</>;

const SAID = { old: "Remove", new: "Add", quote: "Quote" } as const;

/** What it is, at a glance, then its name. */
const Head = ({ box, brand, children }: { box: ReviewBox; brand: boolean; children?: ReactNode }) => (
  <header className="review-head">
    <span className="marks">{children}<LevelMark level={box.level} /><ModeMark mode={box.mode} />{brand && <Plain>{WHO[box.by].name}</Plain>}{box.date && <Plain>Found {box.date.split("-").length > 2 ? "" : "in "}{dayLabel(box.date)}</Plain>}</span>
    <h2 dir="auto"><Rich text={titleOfBox(box)} raw /></h2>
    <p className="dim small">{LEVEL[box.level]}: {LEVEL_MEANS[box.level][0].toLowerCase() + LEVEL_MEANS[box.level].slice(1)}</p>
  </header>
);

const Changes = ({ list }: { list: ReviewBox["change"] }) => (
  <div className="change">
    {list.map((c, i) => c.kind === "text" ? <p key={i} dir="auto"><Rich text={c.text} raw /></p> : (
      <div key={i} className={`change-${c.kind}`}>
        <span className="change-said">{SAID[c.kind]}</span>
        <p dir="auto"><Rich text={c.text} raw /></p>
      </div>
    ))}
  </div>
);

/** `written`: what the file got, in place of the proposal's own text. */
function Body({ box, waiting = false, written }: { box: ReviewBox; waiting?: boolean; written?: ReactNode }) {
  return (
    <>
      {box.edits.length > 0 && (
        <Section title="Your edits">
          <div className="box">{box.edits.map((e, i) => <p key={i} dir="auto">{claimText(e)}</p>)}</div>
          {waiting && <p className="dim small">Apply follows your words over the text below.</p>}
        </Section>
      )}
      {written ?? (box.change.length > 0 && <Section title="Change"><Changes list={box.change} /></Section>)}
      {box.where.length > 0 && (
        <Section title="Where">
          {box.where.map((w, i) => <p key={i} className="where"><FileIcon /><span><Rich text={w} raw /></span></p>)}
        </Section>
      )}
      {box.why.length > 0 && <Section title="Why">{box.why.map((w, i) => <p key={i} dir="auto"><Rich text={w} /></p>)}</Section>}
    </>
  );
}

/** `brand`: the list holds both, so the details name it too. */
export function Proposal({ box, brand, readOnly, onEngaged, ...actions }: ReviewActions & { box: ReviewBox; brand: boolean; readOnly: boolean; onEngaged: () => void }) {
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
  useEffect(() => {
    if (mode) onEngaged();
  }, [mode]);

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
        <Head box={box} brand={brand}>
          {applying ? <Mark tone="blue" icon={<RunningIcon />}>Applying…</Mark> : failed && <Mark tone="red" icon={<FailedIcon />}>Could not apply</Mark>}
        </Head>
        {readOnly && <p className="dim">Read only until you move it to Lydra.</p>}
        {box.cannotApply && !readOnly && <p className="warn-text">{box.cannotApply} You can still edit or dismiss it.</p>}
        {mode === "edit" && (
          <form className="field" onSubmit={(e) => { e.preventDefault(); void saveEdit(); }}>
            <label htmlFor="review-edit">What should change?</label>
            <textarea id="review-edit" rows={3} autoFocus dir="auto" aria-describedby="review-edit-hint" value={words} onChange={(e) => setWords(e.target.value)} />
            <span id="review-edit-hint" className="hint">Apply follows your words over the text below.</span>
          </form>
        )}
        <Body box={box} waiting />
      </div>
    </Pane>
    </div>
  );
}

interface Written { file: string; kind: "old" | "new"; lines: string[] }
/** The removed and added runs of a unified diff. Null when it can't be read, so the raw lines stand in. */
function writtenOf(diff: string): Written[] | null {
  const out: Written[] = [];
  let file = "", left = [0, 0];
  for (const line of diff.replace(/\n$/, "").split("\n")) {
    if (left[0] <= 0 && left[1] <= 0) {
      const at = /^@@ -\d+(?:,(\d+))? \+\d+(?:,(\d+))? @@/.exec(line);
      if (at) { left = [Number(at[1] ?? 1), Number(at[2] ?? 1)]; out.push({ file, kind: "old", lines: [] }); }
      else if (line.startsWith("+++ ")) file = line.slice(4);
      else if (!line.startsWith("--- ") && !line.startsWith("\\")) return null;
      continue;
    }
    const last = out[out.length - 1];
    if (line[0] === "-" || line[0] === "+") {
      const kind = line[0] === "-" ? "old" : "new";
      left[kind === "old" ? 0 : 1]--;
      if (last.kind === kind) last.lines.push(line.slice(1));
      else out.push({ file, kind, lines: [line.slice(1)] });
    } else if (line[0] === " " || line === "") {
      left = [left[0] - 1, left[1] - 1];
      out.push({ file, kind: "old", lines: [] });
    } else if (line[0] !== "\\") return null;
  }
  const runs = out.filter((x) => x.lines.length);
  return runs.length && !left[0] && !left[1] ? runs : null;
}

const Raw = ({ diff }: { diff: string }) => (
  <div className="run-box mono">
    <Fold lines={40}>
      {diff.replace(/\n$/, "").split("\n").map((line, i) => {
        // The two header lines of a file start with three marks and a space.
        const head = /^(\+\+\+|---) /.test(line);
        const kind = head ? undefined : line[0] === "+" ? "add" : line[0] === "-" ? "del" : undefined;
        return <span key={i} className={kind && `diff-${kind}`}>{kind && <span className="sr-only">{kind === "add" ? "Added: " : "Removed: "}</span>}{claimText(line)}</span>;
      })}
    </Fold>
  </div>
);

const Folded = ({ name, children }: { name: string; children: ReactNode }) => {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button type="button" className="show-in" aria-expanded={open} onClick={() => setOpen(!open)}>{open ? "Hide" : "Show"} {name}</button>
      {open && children}
    </>
  );
};

/** What was really written to the files. The raw lines and an edited suggestion stay one press away. */
function WrittenChange({ item, diff }: { item: ReviewAnswered; diff: string }) {
  const runs = writtenOf(diff);
  const many = item.files.length > 1 || new Set(runs?.map((x) => x.file)).size > 1;
  return (
    <Section title="What changed">
      {runs ? (
        <Fold lines={40}>
          <div className="change">
            {runs.map((x, i) => (
              <Fragment key={i}>
                {many && x.file !== runs[i - 1]?.file && <p className="change-file"><code>{claimText(x.file)}</code></p>}
                <div className={`change-${x.kind}`}>
                  <span className="change-said">{x.kind === "old" ? "Removed" : "Added"}</span>
                  {x.lines.every((l) => l === "") ? <p>{count(x.lines.length, "empty line")}</p>
                    : <div className="change-lines">{x.lines.map((l, j) => <p key={j} dir="auto"><Rich text={l} raw /></p>)}</div>}
                </div>
              </Fragment>
            ))}
          </div>
        </Fold>
      ) : <Raw diff={diff} />}
      <div className="folds">
        {runs && <Folded name="raw lines"><Raw diff={diff} /></Folded>}
        {item.edits.length > 0 && item.change.length > 0 && <Folded name="Retro's own suggestion"><Changes list={item.change} /></Folded>}
      </div>
    </Section>
  );
}

/** The owner's own answer: without the proposal's ID, and not the words Lydra wrote itself. */
const saidOf = ({ id, words }: ReviewAnswered) => (/^(applied|dismissed|undone) in Lydra$/.test(words) ? "" : words.startsWith(id) ? words.slice(id.length).replace(/^[\s:,]+/, "") : words);

export function Answered({ item, brand, readOnly, ...actions }: ReviewActions & { item: ReviewAnswered; brand: boolean; readOnly: boolean }) {
  const [confirm, setConfirm] = useState<"undo" | null>(null);
  const act = useAct(actions);
  useReturnFocus(confirm);
  const can = item.cannotUndo === null && !readOnly;
  const [text, tone, icon] = OUTCOME[outcomeOf(item)];
  const said = saidOf(item);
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
        <Head box={item} brand={brand} />
        <div className={`answer t-${tone}`}>
          {icon}
          <div>
            <b>{text} on {dayLabel(item.at)}</b>
            {said && <p dir="auto">You said: {claimText(said)}</p>}
            {item.outcome === "undone" && item.diff && <p>These changes are no longer in the file.</p>}
            {item.outcome === "applied" && (item.cannotUndo ?? (item.diff && "Lydra kept a copy of the old file.")) && <p>{item.cannotUndo ?? "Lydra kept a copy of the old file."}</p>}
          </div>
        </div>
        <Body box={item} written={item.diff ? <WrittenChange item={item} diff={item.diff} /> : undefined} />
      </div>
    </Pane>
  );
}
