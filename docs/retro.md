# Retro

Retro is short for retrospect: looking back at the past to understand it and learn from it. That is what it does with your sessions. It finds what you had to correct or repeat, and suggests changes to your rules, skills and notes, so you repeat yourself less.

There are two ways to use it. To install either, see the [README](../README.md#lydra-band-and-retro).

## In Lydra, on a schedule

On macOS and Linux, Lydra can run Retro for you. It starts with your last 7 days. From then on, the daily review reads the sessions you left more than 3 hours ago. A weekly and a monthly review look for repeats and conflicts. For Claude, the monthly one also looks for rules your agent no longer needs, and tests them before it suggests removing one.

- **Separate reviews.** Daily, weekly, monthly and the project checkup each have a page under **Retro**, then **Reviews**, with a switch, a time, limits, **Run now** and past runs.
- **You decide.** Proposals wait in Lydra, under **Retro** and **Needs You**. Yes applies one, and no closes it. Retro never changes your files on its own.
- **Your plan, your limits.** Each review uses your Claude plan for Claude sessions and your ChatGPT plan for ChatGPT sessions. You set the most calls and proposals per review. With the limits it starts with, expect about 100 calls a month for each of the two.
- **Project checkup.** Off at first. When you turn it on, once a week Claude also reads the code of the project you worked in most, inside your project folders. It suggests up to 3 cleanups and changes nothing. A yes to one of them, in a Claude session, starts a session in that project.
- **More than your limit?** The most important proposals come first. The rest is saved and ranked again next time.
- **Models.** Opus reads Claude sessions and Sol reads ChatGPT sessions, both at medium effort. You can choose others.
- **Who sees what.** Claude sessions go only to Claude, and ChatGPT sessions only to ChatGPT. They go through the `claude` and `codex` commands on your computer. Lydra never touches your login.

An agent can set it up for you too, and you approve the request once in Lydra.

## In a session, when you ask

Ask for a retro at the end of a session (`/retro` in Claude Code, `/retro:retro` when it is installed as a plugin). The agent looks back for corrections you had to give twice and for friction. On the same pass, with no extra command, it checks the instruction files it loaded for rules that repeat each other, conflict, or name something that is gone. It proposes up to three changes to your rules, skills, commands or memory notes, session findings first. Say "trim my rules" and it also tests which rules the agent follows without being told:

```
Summary:  what changes and why, in plain words
Proposal: the exact edit, in one line
Where:    the file it goes in
Because:  the moment in this session that showed the need
Apply?    yes / edit / no
```

Answer each one with `yes`, `no` or your edit. Nothing is written until you say yes to a specific proposal, and a yes to one is not a yes to the others. A quiet session ends with "Retro: nothing worth changing."

### Run it at the end of each session

Add this to your global instructions (`~/.claude/CLAUDE.md`, `~/.codex/AGENTS.md`, or your agent's equivalent):

```markdown
When the session wraps up (I confirm the task is done, say thanks or bye, or ask for a retro), run the `retro` skill and follow it. Never touch rule files, skills or commands without my "yes" to a specific proposal.
```

### Say where your rules live

Retro changes the file you maintain, never a generated copy. If your instruction files are generated, symlinked or `@`-imported from a repo, say so at the top of each ("generated from ~/dotfiles/AGENTS.md, edit that"); retro follows the pointer and proposes the change there.

### The reviewer

Before you see anything, a fresh subagent checks each proposal against the target file and drops the ones that repeat an existing rule, rest on a one-off, or contradict another rule. It turns a new rule into a change to an existing rule, skill text or memory note on the same topic, and it checks that a merge keeps every requirement of both rules. It also applies the ones you approve. Its instructions are [reviewer.md](../tools/retro/skills/retro/reviewer.md). With no setup, the skill reviews with any fresh subagent and applies the approved change itself; an agent without subagents also runs the review checklist itself. In Claude Code, a dedicated agent pins the model and keeps your private notes out of the shared skill. Save it as `~/.claude/agents/retro-reviewer.md`:

```markdown
---
name: retro-reviewer
description: Reviews retro proposals before they are shown, and applies the approved ones. Use only from the retro skill.
model: opus
---

Follow the retro skill's reviewer.md, in review or apply mode as the caller says. The caller gives its path.

Where my rules live: ~/dotfiles/AGENTS.md (the copy in ~/.claude is generated, never edit it).
```

Replace the last line with your own setup.
