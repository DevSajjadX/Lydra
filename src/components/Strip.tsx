// A stretch of time as a bar: a mark for each run, colored by its result, faint ones for what is planned, and a line for now.
import type { ReactNode } from "react";
import type { StripMark } from "../hub";

const pct = (f: number) => `${(f * 100).toFixed(2)}%`;
const runs = (n: number) => `${n || "No"} run${n === 1 ? "" : "s"}`;

/** `axis`: the words under the bar. `cells`: where a day, week or month starts, as fractions. `next`: always says the
 *  count in words, and this when no planned run is left in the bar. */
export function Strip({ title, marks, now, dense, cells = [], axis, next }: { title: string; marks: StripMark[]; now: number; dense?: boolean; cells?: number[]; axis: ReactNode; next?: string }) {
  const n = (kind: StripMark["kind"]) => marks.filter((x) => x.kind === kind).length;
  const [plan, unknown, failed, skipped] = [n("plan"), n("unknown"), n("failed"), n("skipped")];
  const words = [runs(marks.length - plan - unknown), failed && `${failed} failed`, skipped && `${skipped} skipped`].filter(Boolean).join(", ");
  const ahead = next === undefined ? "" : plan ? `, ${plan} to come` : next && `, ${next}`;
  return (
    <section aria-label={title}>
      <h3>{title}</h3>
      <div className="strip">
        <div className={`strip-bar${dense ? " dense" : ""}`} role="img" aria-label={`${title}: ${words} so far${ahead}${unknown ? `, ${unknown} earlier with no record` : ""}`}>
          {cells.map((at) => at > 0 && <span key={at} className="cell" style={{ left: pct(at) }} />)}
          {marks.map((x, i) => <span key={i} className={`${x.manual ? "sm" : "st"} ${x.kind}`} style={{ left: pct(x.at) }} />)}
          <span className="snow" style={{ left: pct(now) }} />
        </div>
        {axis}
      </div>
      {/* A job says the count only when a color in its strip says something went wrong. The strip's name has it already. */}
      {(next !== undefined || failed > 0) && <p className="dim small" aria-hidden="true">{words}{ahead}</p>}
    </section>
  );
}

/** Words that start where their cell starts. */
export const CellAxis = ({ cells, now }: { cells: { at: number; text: string }[]; now: number }) => (
  <div className="strip-cells" aria-hidden="true">{cells.map((c, i) => <span key={c.at} className={c.at <= now && !(cells[i + 1]?.at <= now) ? "now" : undefined} style={{ left: pct(c.at) }}>{c.text}</span>)}</div>
);
