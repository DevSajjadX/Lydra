<img src="public/lydra-app-icon.svg" width="96" alt="Lydra icon: two dragons on a yellow tile">

# Lydra

If you have more than one Claude account, you know the routine: sign out, sign in, look for the session you were just in, and find out that this account is out of usage too.

Lydra keeps all your Claude desktop accounts open side by side, each in its own window. A small icon in the menu bar fills up as you use them, so you can see which one still has room.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/accounts-dark.png">
  <img src="docs/images/accounts-light.png" alt="The Lydra window with four accounts. Personal is at 88% of its 5-hour limit, and Side project is marked Use next.">
</picture>

The accounts in this picture are made up. The reset times and the Opus numbers come from [Lydra Band](#lydra-band-and-retro), which is included.

There's more in the same window: your scheduled jobs, messages from your scripts and agents, and [Retro](#lydra-band-and-retro), which learns from the sessions you've finished.

Lydra is free and open source. It works best on macOS. Linux has everything except syncing between accounts and the list of live sessions. Windows also doesn't have Lydra Band and Retro yet.

## Install

Get the latest version from the [Releases page](https://github.com/Esi-Abolfazl/Lydra/releases). The app isn't code-signed, so your system will complain the first time you open it.

On a Mac, drag Lydra to Applications and run this once:

```bash
xattr -cr /Applications/Lydra.app
```

On Windows, click "More info" and then "Run anyway".

On Linux, install the `.deb` you downloaded:

```bash
sudo apt install ./Lydra_*_Linux_x64.deb
```

## Add your accounts

On a Mac or on Windows, quit your open Claude windows first, or the sign-in may land in the wrong account.

Click **+**, give the account a name, then click **Open** and sign in to Claude as usual. Do the same for the next one. You can give each account a color to tell the windows apart.

On Linux, sign in within 10 minutes of clicking **Open**. After that, the browser opens your default account instead, and you click **Open** again.

## Share sessions between accounts

Say you start something in one account and hit its limit. If your accounts are in the same sync group, the session shows up in the other one too, and you carry on there.

Sync is off until you ask for it. Select an account, choose **Move to…** and put it in a group. Do that for each account you want to share with. This part is macOS only.

A few things to know:

- Lydra backs up a session before sync changes it. The last 10 backups are kept for up to 30 days.
- You can take an account out of a group at any time. It keeps its own copy of what it shared, and Lydra makes that copy once both Claude windows are closed.
- A group can share your saved Claude environments too. Turn on **Sync environments** in the group's ··· menu. Environment variables are never copied.

## Lydra Band and Retro

Lydra comes with these two tools. The first time you open it, it asks which ones you want, and nothing is downloaded before you answer. After that it installs them and keeps them up to date. You can turn each one on or off later, and Settings shows the version you have. Both work on macOS and Linux. Windows comes later.

**Lydra Band** (it used to be called usage-band) puts your 5-hour and 7-day limits above the Claude Code prompt and warns you when you're on pace to run out. You also get the tokens, context, cost and last test run of the session. Lydra uses it too, to show when each limit resets and to warn you before you run out.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/lydra-band-dark.png">
  <img src="docs/images/lydra-band-light.png" alt="Two usage bands. The blue one, labeled WORK, is at 72% of its 5-hour limit and warns that it will be full in 1 hour 19 minutes. The green one, labeled HOME, is at 12%.">
</picture>

The numbers in this picture are made up.

If you already have usage-band or Lydra Band, Lydra uses the one you have and doesn't add a second. [More about Lydra Band](docs/lydra-band.md) covers the details pane and the account colors.

**Retro**, short for retrospect, looks back at your sessions and suggests changes to your rules, skills and notes, so you don't have to correct the same thing twice. Nothing changes until you say yes.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/retro-dark.png">
  <img src="docs/images/retro-light.png" alt="Retro in Lydra, with six proposals. The open one replaces the rule Run the tests before you commit with one that names the command, and says why. The buttons are Dismiss, Edit and Apply.">
</picture>

These proposals are made up too.

It has four reviews:

| Review | What it does |
|---|---|
| Daily | Reads the sessions you've finished |
| Weekly | Looks for what keeps coming back |
| Monthly | Checks your rules and notes |
| Project checkup | Once a week, reads the code of the project you worked in most and suggests cleanups. Off until you turn it on |

Each one has its own switch, time, limits and past runs. Claude reads your Claude sessions and ChatGPT reads your ChatGPT sessions, each on your own plan, and you choose the models.

You can also ask for a retro yourself, at the end of any session. [More about Retro](docs/retro.md) has the details.

### Without the app

Both tools also work on their own in Claude Code. You update them there yourself, and Retro runs only when you ask for it:

```bash
claude plugin install lydra-band --marketplace Esi-Abolfazl/Lydra
claude plugin install retro --marketplace Esi-Abolfazl/Lydra
```

For Codex, Cursor and other agents, Retro is a skill:

```bash
npx skills add Esi-Abolfazl/Lydra --skill retro
```

## Let your scripts and agents reach you

Lydra is also the place where your scripts and coding agents report to you. They can send you a notification or ask to run something on a schedule. An agent's job never runs until you've seen the exact command and approved it. If the agent changes the job later, you approve that too.

Whatever is waiting for you shows up under **Needs You**, and you can dismiss a failed job there. Notifications can also go to Telegram or a webhook, and all of this keeps running when the window is closed.

To set it up, open Settings, then **Agents and command line**. Install the command line tool, add your agent's app and paste the text Lydra copies for you. After that, this works from any script:

```bash
lydra notify --level error "Backup failed" "The disk is full"
```

And these ask for a backup every weekday at 2 in the morning, and for a script on the 1st of each month:

```bash
lydra job add --name backup --at 02:00 --weekdays 1,2,3,4,5 -- /path/to/backup.sh
lydra job add --name invoices --at 09:00 --month-days 1 -- /path/to/invoices.sh
```

An agent can also set up Lydra for you: app settings, sync groups, what each channel hears and, on macOS and Linux, Lydra Band and Retro. It sends one request, and nothing changes until you approve it under **Needs You**:

```bash
lydra setup ask --why "Start with a small budget" review.enabled=true review.limits.dailyCalls=5
```

`lydra --help` has the rest.

On Linux, this part runs as a systemd service for your user, so it needs a system with systemd. It stops when you log out and starts again when you log in. To turn it off, run `systemctl --user disable --now lydrad`. Lydra leaves it off until you turn it on again in the window. Removing the package stops it too.

On Windows, it starts when you log in, and Lydra starts it again if it ever crashes while Lydra is open. To turn it off, open Task Manager, go to **Startup apps** and disable **Lydra background hub**. From your next login on it stays off, until you turn it on again in the window. When you stop a job on Windows, or it runs past its time limit, it ends at once and gets no chance to clean up.

## Add a home server

The background part of Lydra also runs in Docker, so a NAS or a server can run jobs and report to your own computer. In a clone of this repo, on the server:

```bash
docker compose -f docker/compose.yml up -d
docker exec lydrad cat /data/owner.token
docker exec lydrad lydra token show --fingerprint
```

The last two commands print a token and a fingerprint. In Lydra on your computer, open **Machines**, click **+** and paste them in. Treat that token like a password: whoever has it can approve jobs on the server. If you only want the notifications, use the token from `docker exec lydrad lydra token show` instead.

Set your time zone with `TZ`, and the user that owns the files with `PUID` and `PGID`. Everything is stored in `./data`, so back that folder up. Scripts have to be mounted into the container before a job can run them; the [compose file](docker/compose.yml) has an example.

When you update Lydra on your computer, update the server as well. And please don't open port 7878 to the internet. Use your home network or a VPN.

## Your Claude login stays yours

Lydra never reads, stores or sends Claude tokens or cookies. You sign in to Claude itself, in Claude's own window. Lydra goes online for updates of the app and its two tools, to deliver your notifications and to talk to the machines you added. That's all. If you turn on Retro, it runs the `claude` and `codex` commands you already have, and those talk to Claude and ChatGPT with your own login.

Updates install on their own. For the app, you can turn that off in Settings. Lydra Band and Retro always stay up to date.

## Nice extras

To make the text in Lydra larger, press Command and + (Ctrl and + on Windows and Linux). Command and 0 brings back the normal size.

If you want the limits in a script, there's a small tool inside the app:

```bash
/Applications/Lydra.app/Contents/MacOS/lydra-status --json
```

## Work on Lydra

You need Rust, Node and pnpm.

```bash
pnpm install
pnpm tauri dev
pnpm test
```

The [changelog](CHANGELOG.md) has what's new, and the reasons behind the bigger decisions are in [docs/adr](docs/adr).

MIT licensed, except [tools/retro-automation](tools/retro-automation), which has [its own license](tools/retro-automation/LICENSE.md). See [LICENSE](LICENSE) and [NOTICE](NOTICE).
