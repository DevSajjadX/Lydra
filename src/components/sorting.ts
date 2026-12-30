// Drag to reorder, the same as in Qanary (its `utils/motion.ts` and ADR 0010).
import { rectIntersection, type CollisionDetection, type Modifier } from "@dnd-kit/core";

export const noMotion = () => window.matchMedia?.("(prefers-reduced-motion: reduce)").matches ?? false;

/** Up and down only: a sideways drag would scroll the whole view. */
export const verticalOnly: Modifier = ({ transform }) => ({ ...transform, x: 0 });
export const VERTICAL_SCROLL = { threshold: { x: 0, y: 0.2 } };

/** A key press lines the row up with one edge of its target. The overlap that a pointer drag uses would still pick a
 *  tall row's own place over a short neighbor. */
export const sortCollision: CollisionDetection = (args) => {
  if (args.pointerCoordinates) return rectIntersection(args);
  const { top, bottom } = args.collisionRect;
  return args.droppableContainers
    .flatMap(({ id }) => {
      const r = args.droppableRects.get(id);
      return r ? [{ id, data: { value: Math.min(Math.abs(r.top - top), Math.abs(r.bottom - bottom)) } }] : [];
    })
    .sort((a, b) => a.data.value - b.data.value);
};

/** A dropped row, and any sibling that still moves aside, glides into its place. Call before the new order renders. */
export function settleDrop(node: Element | null) {
  if (!node?.parentElement || !node.animate || noMotion()) return;
  const before = [...node.parentElement.children].map((el) => [el, el.getBoundingClientRect().top] as const);
  // After React's commit, before the paint.
  requestAnimationFrame(() => {
    for (const [el, from] of before) {
      const dy = from - el.getBoundingClientRect().top;
      if (!dy) continue;
      const lift = el === node ? { zIndex: 2 } : {};
      el.animate([{ translate: `0 ${dy}px`, ...lift }, { translate: "0 0", ...lift }], { duration: 180, easing: "cubic-bezier(0.23, 1, 0.32, 1)" });
    }
  });
}
