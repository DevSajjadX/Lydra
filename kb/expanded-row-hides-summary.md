---
name: expanded-row-hides-summary
description: A compact row that expands in place hides its summary (mini meters, counts) while open, because the details show the same data in full; a selected row in the list and details layout keeps it
metadata:
  type: feedback
---

A compact row that expands **in place** hides its own summary while it is open, because the full values stand right under it.

A selected row whose details open in the pane **beside** it keeps its summary. No screen in Lydra expands a row in place now, so the accounts list always shows its 5h and 7d meters.

**Why:** the owner rejected an open row that still showed the mini meters above the full ones. After the list and details redesign the rule was carried over by mistake, and on 2026-12-28 the owner said: "it was for the old design, when an account selected, its details showed in its down". With the meters hidden, the selected account can't be compared with the others.

**How to apply:** hide a summary only when the expanded view stands in the same row or card. When a layout changes, check again whether each old rule still has its reason.
