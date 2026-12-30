---
name: Lydra
description: A classic Mac app with a gray sidebar, a list, details, and saffron as the only accent.
colors:
  page: "#ffffff"
  ink: "#1d1d1f"
  dim: "#6a6a6f"
  line: "#e6e6e8"
  side: "#ececee"
  group: "#f6f6f7"
  saffron: "#ffc606"
  saffron-ink: "#101012"
  sel: "#ffefb5"
  sel-edge: "#7a5c00"
  att: "#b8402c"
typography:
  title:
    fontFamily: "-apple-system, BlinkMacSystemFont, SF Pro Text, system-ui, Segoe UI, sans-serif"
    fontSize: "15px"
    fontWeight: 650
    lineHeight: "20px"
  body:
    fontFamily: "-apple-system, BlinkMacSystemFont, SF Pro Text, system-ui, Segoe UI, sans-serif"
    fontSize: "13px"
    lineHeight: 1.4
  small:
    fontFamily: "-apple-system, BlinkMacSystemFont, SF Pro Text, system-ui, Segoe UI, sans-serif"
    fontSize: "12px"
  mono:
    fontFamily: "ui-monospace, SF Mono, Menlo, monospace"
    fontSize: "11.5px"
rounded:
  control: "6px"
  row: "8px"
  box: "10px"
spacing:
  s1: "4px"
  s2: "8px"
  s3: "12px"
components:
  button-primary:
    backgroundColor: "{colors.saffron}"
    textColor: "{colors.saffron-ink}"
    rounded: "{rounded.control}"
    height: "26px"
  list-row-selected:
    backgroundColor: "{colors.sel}"
    textColor: "{colors.ink}"
    rounded: "{rounded.row}"
---

# Design System: Lydra

## Overview

**Creative North Star: "The tool that came with the Mac"**

Lydra looks like a utility the system shipped with: a source list, a list and details, in the
system font. It is for people, with a small dose of ADHD: the main point comes first, and
different things look different, as a code editor colors syntax. Its text explains like a friend.

It is not a dark operations dashboard, and it has no card per type of thing.

The values above are the light theme. `src/tokens.css` owns every value for both themes, so change it
there first.

**Key Characteristics:**

- One saffron button per view, pinned at the bottom of the details.
- Every status, level, type and file has its own color and icon (The Theme Rule), never color alone.
- Light and dark are equal. Both follow the system.

## Colors

Neutral surfaces, one saffron accent, and the text theme.

### Primary

- **Saffron** (`--saffron`): a fill with ink text on it. Main button, current place, switches that are on.
- **Pale saffron** (`--sel`, with a 1px inset `--sel-edge`): the selected row. Dim text on it uses `--sel-dim`.

### Neutral

- **Page, sidebar, group** (`--page`, `--side`, `--group`): the three surfaces.
- **Ink and dim** (`--ink`, `--dim`): text, and second lines.
- **Line, button edge, control edge** (`--line`, `--btn-edge`, `--ctl-edge`): hairlines, buttons, and fields
  or switches. Fields and switches have no text that marks them, so their edge is darker.

### Text theme

`Marks.tsx` draws these, and `--t-*` in `tokens.css` holds the values. Every one is at least 4.5:1 on the page, a box and the selected row, where dim text uses `--sel-dim`.

| Token | Means |
| --- | --- |
| `--t-red` | failed, High, old text |
| `--t-rose` | dismissed: your no, not a failure |
| `--t-amber` | asks for you, Medium, stopped, undone |
| `--t-green` | worked, on, applied, new text |
| `--t-blue` | running, edited, Daily |
| `--t-violet` | when it runs, Weekly |
| `--t-pink` | Monthly, Notes |
| `--t-file` | a file, a path, code in a sentence (with the mono font). A command the owner decides on stays in ink |
| `--dim` | off, not run yet, Low, a date |

### Fact map

Retro and Jobs. Each kind of fact, with its color, its icon (`icons.tsx`) and its word.

| Fact | Value: color, icon |
| --- | --- |
| Job state | Needs approval, Change waiting, Not loaded: amber, circle with "!" · Running: blue, play · ok: green, check · failed: red, x · stopped: amber, stop · Disabled: gray, pause · never ran: gray, dashed circle |
| Review state | On: green, power · Running: blue, play · Waiting, last run skipped, Not run yet: gray, dashed circle · Off, Disabled: gray, pause · Needs a folder, Needs Claude: amber, circle with "!" · Can't run: red, x · Last run worked: green, check |
| Run in a bar | worked: green tick · failed: tall red tick · stopped: amber square · skipped: hollow box · planned: short gray tick. The count stands under the bar in words |
| Answer | Applied: green, check · Edited and applied: blue, pencil · Dismissed: rose, ban · Undone: amber, back arrow |
| Level | High: red, two arrows up · Medium: amber, equals · Low: gray, arrow down |
| Review type | Daily: blue, one day · Weekly: violet, week · Monthly: pink, month · Checkup: amber, folder with a lens · Notes: pink, notebook |
| Past run | proposals or nothing to change: green, check · Failed: red, x · Skipped: gray, dashed circle · Stopped: amber, stop · Proposal limit, Call limit: amber, gauge |
| When | violet, clock |
| File or path | teal, page, mono font |
| Date, brand | gray, no icon |
| Change | Remove, Was: red box · Add, Now: green box |

### Named Rules

**The Theme Rule.** A fact that repeats down a list is a `Mark`: its color, its icon and its word, the same on every screen. Never a
gray line of facts joined with dots. Test a picture of 6 or more rows: the status, level and type of each are clear in two seconds.
Retro and Jobs follow it. The other lists still have gray second lines. They wait for the owner's yes.

A row with a state icon at its start repeats the state's color and word in its second line, without the icon. The details of a thing
start with the same state, with its icon.

A change shows as red and green boxes of what was really written; raw lines open with one press (`WrittenChange`). Text the owner decides on
or that was written keeps every character: code marks are dimmed, never hidden.

**The One Emphasis Rule.** Color is the emphasis. Colored text has the normal weight, the small size and a thin icon,
in a list and in the details. Only names and titles are bold, and they have no color.

**The Own List Rule.** Things with a different purpose (waiting and saved) get their own tab or list, never one list with a heading halfway.

**The Saffron Rule.** Saffron is only ever a fill. It is never text, a thin line, a badge or a warning.

**The Mark Rule.** The dragons in the sidebar have their own color (`--brand`), and are larger than the place icons when
the sidebar shows icons only. In the text color they read as one more place. On a saffron tile they read as the current place.

**The Meter Rule.** Meter colors belong to Lydra Band (`meterColor` in `src/format.ts`). Lydra never sets
its own. The one exception is Fable's violet (`--sfab`).

## Typography

**Font:** the system font. Commands, paths and source names use the system monospace. Numbers are tabular.

### Hierarchy

- **Title** (650, 15px): the place or page name in the toolbar.
- **Body** (400, 13px): rows and values. A row's name is 600.
- **Small** (400, 12px): second lines, hints and section labels.

## Layout

| Window | Shows |
| --- | --- |
| 900px and up | Sidebar 200, or 84 with icons only; list 360, details |
| 680 to 899px | List and details. The toolbar title is the menu of places |
| 400 to 679px | One column. Details replace the list, with a named Back button |

The owner sets the list's width with the divider: drag it, use the arrow keys, or double-click for 360px. One width serves every
place and is kept. List and details never get less than 320px each.

The toolbar's first button (Control-Command-S) switches the sidebar to icons only and back. There, the mark stands
under the window buttons, names are tooltips, and each count, number or dot is one badge at the icon's top right.

Every form or page that replaces the details has a Back arrow left of its title, never only a Cancel at the bottom: the owner wants to return at once, from the top left. In one column the toolbar's Back does this. Both ask before a changed form closes.

Command (Ctrl) plus and minus zoom the whole window from 100% to 200%, and 0 resets it. The size is kept. The page never
gets smaller than 320 by 360, so a small window zooms less. The macOS window buttons keep their size, and their room with them.

The toolbar is 52px high, the pinned action bar 56px. Spacing steps are 4, 8 and 12px.

## Elevation & Depth

Flat. Surfaces and hairlines separate things. Only menus and the question dialog have a shadow (`--shadow`).

## Shapes

Controls have a 6px radius, rows 8px, boxes 10px. A list inside details sits in one box with hairlines
between its rows.

Small radii: 4px for tags, inline code and focus rings around text; half the height for tracks and switches; 1 to
3px for ticks and the strips (`Strip.tsx`): a job's day, and the week, month or year of a review.

## Motion

1. Motion answers a mouse click or a rare event. After a key press there is none.
2. Only opacity and transform. Exception: the color of a switch.
3. Things fade in or move up to 8px. Row slides are the only longer move. Nothing bounces, loops or staggers.
4. Things leave at once. Focus and clicks never wait for motion.
5. One entrance per container: its content is already there.
6. Numbers, commands and logs never move or fade.
7. Reduced motion keeps fades and drops movement.
8. A button that ignores presses must look off. Its Cancel still works and does not.
9. A filtered list shows its new rows at once: another filter or search never animates.

Times and distances are tokens in `tokens.css`. `data-keys` on the root (the last input was a key) and reduced
motion set them to zero there, so new motion that uses the tokens follows rules 1 and 7 by itself.

- A late message or inline question: class `fade-in` (`.pane-note` has it already).
- A list whose rows leave and join: `useRowSlides(listRef, keys, ready, view)` (`view` names the filter) and `data-slide="<key>"` on rows and group headings. Not Notifications.
- One level deeper or back: `nudge(1 | -1, selector)` in the click's handler (`motion.ts`).
- Pinned buttons that ignore presses: `Pane`'s `arm`, and `arming` after a decision.
- A question: `ConfirmDialog`. A popover with fields: `Menu` with `dialog`.
- What the owner decides on changed: `Pane`'s `version` shows the new one from its top, with no motion.
- A result that is fine is green with a check, in a row and in its details.

## Components

The parts live in `src/App.css` and `src/components/`. Use them before you write a new one.

- **Buttons** (`.btn`, `.primary`, `.quiet`, `.danger`, `.icon-btn`): at least 26px high (32px in the pinned bar), growing with larger text, as selects do. A
  destructive button has red text and a red edge, never a red fill.
- **Navigation** (`Frame.tsx`): the sidebar and the menu of places.
- **List** (`.lrow`, `useRoving.ts`): one Tab stop. Up, Down, Home and End move. The selected row has
  `aria-current="true"`. A list whose rows hold buttons is a grid (`Accounts.tsx`, `NeedsYou.tsx`, `Jobs.tsx`): Right reaches the button (`onGridKeyDown`). "Edit order" in the ⋯ menu puts a grip in place of each account's chip, until Done (`sorting.ts`, the same as in Qanary): drag it, or press Space, the arrow keys and Space. Notifications rows mark as read, so arrow keys and clicks select them, never focus alone.
- **Two panes** (`TwoPane.tsx`): list (with an optional top that stays and a foot), details and the pinned bar (`Pane`). `PaneBar`
  runs the toolbar line over both: the list's part, then the open item's head.
- **Fact rows** (`.box.facts`, `.fact`, `Facts.tsx`): a name on the left, its value and action on the right. A long name wraps and takes at most half. `Facts.tsx` also holds an agent's claims, the command box and a run's output.
- **List filters** (`Notifications.tsx`, `ChanTop` in `Channels.tsx`): segments, a text field and a removable chip for each other filter, above the scrolled list. Day and machine headings stick.
- **Channels** still marks only a failure, with an icon and red words, until it follows The Theme Rule. This Mac has no heading; other machines do.
- **Saving at once** (`ChannelIo` in `useHub.ts`): a switch, radio or menu shows the new value while it saves, writes of one machine arrive in order, and a failure puts the value back and says why. State is kept by machine and name, so a late answer lands where it belongs. A save that worked is the state until a read succeeds.
- **Who tells a failure** (`useHub.ts`): what started the write shows it while it is on screen. Once it is gone, and for a failed account action, restart, update or action on a notification, it goes to the window's one list, never to speech alone: one entry per thing, until Dismiss or the same thing working. The list shows one line, the newest with "(and n more)", in the footer of every place (Accounts: its sync line), under what scrolls. What already stands with its thing (the Updates row, the open notification) is left out. It is read out once. A plain line under a list ("phone removed.") never replaces a failure and goes at the next action.
- **One form in the details** (`ChannelDetails.tsx`): a token, a field or the source picker, with its buttons in the pinned bar. Whatever would close a changed one asks the discard question (Escape, Back, another row or place); its Cancel button closes without one, as on the other screens. While it saves, nothing else opens. A token, address or chat ID stays in its input, and shared state holds none of them.
- **Text that decides** (`cmdText` and `CmdText`): every command, folder, variable name and value shown for a decision goes through both. Argument borders and hidden characters show, right-to-left words keep their order, and a word breaks only when wider than the box.
- **Decisions** (`JobDecision.tsx`): the reviewed version stays on screen and is what gets sent. A newer one turns Approve and Dismiss off. After "Show new version" the notice names the changed fields and the details show was and now, until the decision or the next version. Needs You and Jobs share these bodies, and `decide` in `App.tsx` runs every job action, so both know what runs and what failed.
- **Failed jobs** (`NeedsYou.tsx`, `foldedJobs`): after five, one "Show N more failed jobs" row holds the rest until the visit ends. A selected item is never behind it, counts stay whole and opening it animates nothing.
- **Dismissing a failed job** (`useDismissedJobs.ts`): Dismiss stands beside Run again and takes the job out of Needs You and every count. It comes back when it fails in another way, or works and then fails again. Jobs still shows the failure, says it was dismissed and can bring it back. A failed Retro review has the same Dismiss, kept for each brand and review; its page offers the way back.
- **First launch** (`ToolsStep.tsx`): the only step that takes the whole window. One decision, two switches, Continue in the pinned bar. One short line says what each tool is. How it works, whose plan it uses and its limits stand on the tool's own page.
- **Built-in tools** (`ToolsGroup.tsx`): one row each with name, installed version and one status line, red only for a failure. They update by themselves, so there is no update button.
- **Agent claims**: shown in full where the owner decides. An approved job folds them behind "Show what the agent reported".
- **Words**: a job is Disabled, and "Disable" and "Enable" change it. A channel's sources use "Turn off" and "Turn back on", settings switches On and Off.
- **Notification levels** (`levelOf`): failed, warning and success have an icon. A plain message has none; its row keeps the slot so titles line up.
- **Task warnings**: on macOS they are Needs You items only. Windows and Linux show them above the account list.
- **Long text** (`Fold` in `Facts.tsx`): a command or a list of names folds with "Show all", never where it is being decided on.
- **Sheet** (`LaunchdSheet.tsx`): a dialog for a choice list. Each tick saves at once. Ticks are off until this opening has read the list.
- **Pinned buttons** (`useSettled.ts`): in Needs You, Jobs, Channels, Machines and the account's remove question they ignore presses for 700 ms after what they decide appeared and ignore the second click of a double click. A press counts from where the button went down. One exception: Return in a form somebody typed in submits at once. An ignored press moves no focus, so a button that waits uses `aria-disabled`, not `disabled`. `useStill` does the same for a button in a list that can move. The bar looks faded while it waits, where `Pane`'s `arming` or a later `arm` says so; a first opening looks as usual. It wraps to two rows when larger text does not fit.
- **Settings** (`Settings.tsx`, `Agents.tsx`): one page with no list. One box per group with hairlines between its rows: General, Menu bar (or Tray) and sync, Updates, Tools, and the Agents row in a box without a heading. A control saves at once; a failure keeps the old value and says why in its row. A result stands where the press was: in the row, or under it.
- **Machines** (`Machines.tsx`, `AddMachine.tsx`): list and details. The problem stands at the top, its fix in the bar, and a changed certificate never gets the saffron button. Adding shows the steps in the details; the token stays in its input, and the old fingerprint shows beside the pasted one.
- **Machine status** (`useHub.ts`): the saved list comes at once, then each machine answers by itself; until then it is "Checking…", never "none".
- **Keys** (`App.tsx`): Command (Control on Windows and Linux) with the number of a place, `[` and `]` (back, forward), `,` (Settings), F (filter), N (add in Accounts, Channels and Machines), R (refresh), O (Accounts), Control-Command-S (sidebar), Backspace (delete the open notification) and Enter (the main button of the open form, when it stands in the pinned bar). Escape cancels a question, closes a form or goes back.
- **Held keys and double clicks** (`App.tsx`, the whole window): a repeated Enter does nothing (a new line in a text area still repeats), nor does a repeated Space outside a text field. The second click of a double click that lands on something else does nothing.
- **Removing** an account, a job, a channel or a machine has one form: "Remove <thing>…" stands last in the
  details, never in the pinned bar. The question stands in `Pane`'s `note`, "Cancel" and "Remove <thing>" in the
  pinned bar. A source, a notification, an agent app and a session ask inline.
- **Notices about other machines** (`NoticeFoot`): with rows on screen in Needs You, Notifications, Jobs and Channels they
  stand in the list's footer, at most two, then "and N more". Callouts stand above only a list with no rows.
- **Footers**: a list's footer shows only with something to say. It is as high as the pinned bar, so their top
  lines meet. It takes its room from the list, so no row and no pinned button moves.
- **Late messages** (`Pane`'s `note`): an error or a changed request sits between the scroll area and the pinned bar, so no button moves.
  An error about a list's row or a whole list goes to the footer under the list, outside its scroll (`ErrorLine`), so no row moves. `Failed` in a list is for a list with no rows yet.
- **Focus and scroll**: a focus move in Notifications, by key or script, ends with the row fully in view. The list holds what you read only when its rows change. Each list keeps its own scroll offset.
- **Menu** (`Menu.tsx`): the only popover. A click outside only closes it. With `dialog` it holds form fields.
- **Views** (`Views.tsx`): warning, error with a retry, empty and loading.
- **Questions** (`Discard.tsx`): `ConfirmDialog` is the only question dialog. A form with `data-name` is named in the discard question. The safe button has the focus. A
  form calls `useDirty`, puts its ref on the form's root, and leaving it asks first. The question closes by itself when its draft is gone.
- **Busy buttons:** `aria-disabled` plus a guard in the handler, so the focus stays. `disabled` is for a button
  that cannot act at all. While a form's Cancel is off, its Back is off too. While one agent action runs, no other starts on that page.
- **Icons** (`icons.tsx`): every icon comes from Lucide.

## Do's and Don'ts

### Do:

- **Do** keep body text at 4.5:1 and control edges and focus rings at 3:1, in both themes.
- **Do** show focus on every control: a 2px ink ring, 2px outside it, or inside where the box would cut it. The details' scroll area shows its ring on their heading.
- **Do** keep a loading list as high as the list that replaces it.
- **Do** let long names wrap. Shorten only in the toolbar, with the full name on the page.

### Don't:

- **Don't** put a box inside a box.
- **Don't** put a small label above a heading, or a colored bar down one side of a box.
- **Don't** draw an icon by hand or type a character as an icon.
- **Don't** stack headings over paragraphs on a help page. One short paragraph says what the thing is, then rows with an icon, a name and a short text (`AboutRetro`). Cut repetition, never a fact.
- **Don't** hide a row's own content when it is selected. Its details open beside it, and the list stays comparable (a selected account keeps its small meters).
