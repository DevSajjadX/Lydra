---
name: band-clicks-need-no-client
description: Lydra Band's desktop click areas are native Buttons, never a Client; a Client that misses its deadline prints its error over the cards
metadata:
  type: project
---

The desktop band draws its click areas as plain `Button`s that wrap an invisible `Svg`. It uses no `Client` there, and it never retries a surface whose Client failed.

**Why:** a `Client` runs in its own frame with a deadline. On a busy Mac the frame misses it, and the Claude app prints the reason over the cards until the next redraw. The owner saw this twice: as text that stayed (fixed in 0.2.2 by dropping the layer), then as a flash every 30 seconds, because that fix tried again (2026-12-29, fixed in 0.16.4).

**How to apply:** add no `Client` to the desktop band. Lay the Buttons over the cards on `desktop` only: VS Code and the mobile apps draw a Button's label in place of its picture, which puts text over the cards again. The details pane and the terminal band still have one, and it can flash once per window. In the engine a `Box` width is a number or a whole percent: `33.3%` is refused and the whole band disappears.
