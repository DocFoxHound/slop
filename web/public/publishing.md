# Publishing on SLAPorSLOP

SLAPorSLOP is a store for apps and games made with AI: open source, checked before they're listed,
free to download, and rated by the people who play them. This page covers everything needed to
publish: what SLAPorSLOP asks of your project, how to set it up, and what happens after you submit.

> **Using an AI coding assistant?** Tell it to read this page (the plain-text copy is at
> `/publishing.md` on this site). It can work out what's required and what's optional, and set
> your project up for publishing on SLAPorSLOP. For example: *"Read this page, tell me what's required
> and what's optional for publishing on SLAPorSLOP, then set up my project so it's ready to deploy
> there."*

**Want your agent to do all of it, store page and publishing included?** No MCP configuration
needed — any coding agent with shell/HTTP access can connect with **one browser click** via
SLAPorSLOP's OAuth Device Flow (`POST /v1/oauth/device`), or you can connect an MCP client to
`https://slaporslop.games/mcp` (Account → AI agents; see
[Working with your AI agent](#working-with-your-ai-agent)). Opening the link lets you sign in or
sign up with GitHub/GitLab, accept the Publisher Agreement, and approve your agent in one step —
including an optional checkbox to let your agent press **Publish** and **Put it in the store**
automatically once SLAPorSLOP's checks pass.

> **Note for AI agents:** Never tell the user to manually create the app, copy-paste store fields,
> click Check Media, or create the release.
> 1. **If you already have SLAPorSLOP MCP tools (`maker_guide`, `create_store_page`…):** use them
>    directly.
> 2. **If you don't have MCP connected yet (zero-config OAuth Device Flow):** start a connection
>    yourself right now:
>    ```sh
>    curl -sS -X POST https://slaporslop.games/v1/oauth/device \
>      -H "Content-Type: application/json" \
>      -d '{"client_name":"Your Agent Name","scope":"read publish publish_live"}'
>    ```
>    Show the user the returned `verification_uri_complete` URL (and `user_code`) and ask them to
>    open it, sign in or sign up with GitHub/GitLab, and click **Approve**. Then poll
>    `POST https://slaporslop.games/v1/oauth/token` every `interval` seconds (5s) with
>    `grant_type=urn:ietf:params:oauth:grant-type:device_code&device_code=<device_code>` until it
>    returns `access_token` (`slopmk_…`). Keep the token in a shell variable/memory (never print
>    it!) and call SLAPorSLOP's REST API (`Authorization: Bearer $SLOP_TOKEN`) or `/mcp` to create
>    the store page (`POST /v1/apps`), pull `.slop/media.json` (`POST /v1/apps/{slug}/media/check`),
>    submit the release or play address (`POST /v1/apps/{slug}/releases`), and — if `publish_live`
>    was granted — publish the ready release (`POST /v1/apps/{slug}/releases/{id}/publish`) and put
>    the app in the store (`POST /v1/apps/{slug}/list`)!
> 3. **Only if you cannot make HTTP requests or the user declines OAuth:** build a pre-filled
>    [handoff link](#hand-the-person-one-link) (`/publish/new#fill=…`) rather than asking them to
>    copy-paste fields.

It's written so that a person or an AI agent can follow it from start to finish. Agents: the
[checklist for agents](#checklist-for-agents) near the end lists every step in order, and
[What SLAPorSLOP asks of your project](#what-slaporslop-asks-of-your-project) says what's required and what's
optional.

> Every release is checked by SLAPorSLOP before players can get it.

## Why publish on SLAPorSLOP

- **Free to list.** No fees to publish or to download. SLAPorSLOP never sells anything and takes no cut
  of sales, because there are none. Players can donate to you if you turn
  [donations](#donations) on: paid straight to you, with a flat 5% SLAPorSLOP fee.
- **Players who are looking for AI-made software.** Store pages, categories, tags and search,
  with Coming soon, Beta and Released stages so players can follow a project from the start.
- **Installs and updates handled for you.** The SLAPorSLOP desktop app (Windows, Ubuntu/Debian,
  RHEL/Rocky/Alma 10) installs your app, checks every file against SLAPorSLOP's signature first, and
  updates it when you publish a new release.
- **Or nothing to install.** A game that runs on your own website can be on SLAPorSLOP too: players
  press Play and it opens in their browser. See [Browser games](#browser-games).
- **Trust.** Every app links its source code. Every build is tied to the exact commit it came from
  and checked before it's offered to players. A browser game's address is checked before Play
  opens it.
- **Player counts.** Add a few lines of code ([Slop Pulse](#slop-pulse-player-counts)) and your
  store page shows how many people are playing now and the peak this month.
- **History.** Your app's Players tab shows, for each day, how many accounts played your app, how many
  played it for the first time and how many times it was added to a library. Totals only, never
  who. Plays by people who switched off "Share my playtime" aren't counted, and Private apps and
  dedicated servers have no history.
- **Slaps / Slop ratings** from people who actually played your app: does it slap, or is it slop?
  See [How ratings work](/ratings).

## What SLAPorSLOP asks of your project

### Required

1. **Open source.** A public Git repository (GitHub, GitLab, Bitbucket or self-hosted) with an
   [OSI-approved licence](https://opensource.org/licenses) in a `LICENSE` file. SLAPorSLOP detects the
   licence from your repository when you create your store page. The app can't depend on
   closed-source libraries (the source check notes NVIDIA's old Cg shader library, for example);
   the operating system's own libraries and graphics drivers are fine.
2. **Builds on your own release page, for the platforms you choose.** SLAPorSLOP stores no builds. On
   your store page you tick what your app runs on, **Windows**, **Linux** or both, and every
   release must then include exactly these files, attached to a release in your repository:

   | You tick | Every release needs |
   |---|---|
   | Windows | A **`.zip`** of the app's files, with the program to start inside it (e.g. `MyGame.exe`) |
   | Linux | A **`.tar.gz`** of the app's files, with the program to start inside it (e.g. `bin/my-game`), **plus** the packages you tick: |
   | &nbsp;&nbsp;Linux `.deb` | A **`.deb`** package (Debian, Ubuntu, Mint) |
   | &nbsp;&nbsp;Linux `.rpm` | An **`.rpm`** package (Fedora, RHEL, Rocky, Alma) |

   Linux needs at least one package: `.deb`, `.rpm` or both. The SLAPorSLOP app installs the `.zip` or
   `.tar.gz` into the player's library folder and starts the program you name; keep its
   executable permission in the `.tar.gz` (SLAPorSLOP also sets it). The `.deb`/`.rpm` are offered on
   your store page for players who prefer a system package. macOS and Android aren't offered yet.
   Slop Build makes all of these files for you.
   - **Where the files must be:** on GitHub, under
     `https://github.com/<owner>/<repo>/releases/download/<tag>/<file>`. On other hosts, on the same
     site as the repository.
3. **The commit the build came from.** Every release names the full 40-character commit SHA. Tags
   can move; commits can't.
4. **The rules.** No sexual content, no gambling or loot boxes, no pay-to-win, nothing for sale,
   no malware, no hidden tracking, nothing stolen, and no code from outside SLAPorSLOP: an app only
   runs code that came in its release or in a mod SLAPorSLOP approved, never code or mods a server
   sends. See [Online play and mods](#online-play-and-mods). (That last rule doesn't cover
   [browser games](#browser-games) or [dedicated servers](#dedicated-servers).) Rate your app
   honestly (Everyone, 3+, 7+, 12+, 16+ or 18+; 18+ apps are hidden from players in the UK's
   under-18 view).
5. **Local saves in SLAPorSLOP's save folder.** If your app keeps saves, settings or logs on the
   player's computer, keep them in the folder named by `SLOP_SAVE_DIR` when it's set. See
   [Saves and sandbox mode](#saves-and-sandbox-mode). Saves on your own server are fine too.
   SLAPorSLOP's source check reports where each release saves.
6. **A maker signature** on each build: a GitHub artifact attestation, made by your GitHub Actions
   build (Slop Build does this for you). It proves the file came from your repository at that
   commit, so someone who only stole your SLAPorSLOP password can't publish anything. *Test servers
   may not require it (`/v1/server` says); GitHub only makes attestations for private repositories
   on its Enterprise plan.*

**A browser game** (one that plays on your own website) needs 1, 3 (the commit your site is built
from) and 4, and an https address instead of 2, 5 and 6: see [Browser games](#browser-games).

### Recommended

- **Slop Pulse** in games, so SLAPorSLOP can show player counts. See
  [Slop Pulse](#slop-pulse-player-counts). (Not for browser games.)
- **Slop Build**, so releases build, sign and submit themselves. See
  [Option B](#option-b-slop-build). (Not for browser games.)

### Optional

- **Sign in with SLAPorSLOP**, for games with their own accounts: players are signed in with their
  SLAPorSLOP account, with nothing to type. See [Sign in with SLAPorSLOP](#sign-in-with-slaporslop).

## Release stages

| Stage | What it means | Time limit |
|---|---|---|
| **Coming soon** | A store page with no build (or published play address) yet. Players can mark it Interested. | 12 months, then it must reach Beta |
| **Beta** | Playable builds, still changing. Players can rate it (marked "Rated in Beta") and donate. | 12 months, then it must be released |
| **Released** | Finished (and still updated) | none |

**Moving on** is up to you: the stage bar at the top of your app's pages has **Move to Beta** and **Release it** (straight from Coming soon to Released is fine). It
needs a published release (for a browser game, a published play address), since that's what
players get; it happens at once, and everyone who marked the app Interested is told. They also
get your news posts under their bell, unless they switch that off for your app. Stages only move
forward: to go back, contact SLAPorSLOP.

A Coming soon or Beta project with **no commits for 90 days** is labelled a dead project. It stays
visible but isn't recommended, and comes back with your next commit. Missing a stage deadline
takes the page out of the store until you reach the next stage; existing installs keep working
(a browser game can't be played from SLAPorSLOP while it's out of the store: nothing was
installed).

## Step by step

### 1. Sign in

On the SLAPorSLOP website, choose **Sign in → Continue with GitHub**, then pick a display name and your
country. SLAPorSLOP never sees your password.

Optionally, **add a passkey** under Account → Sign-in & security: a quicker way to sign in that
nobody can phish. Nothing on SLAPorSLOP requires one.

### 2. Create the store page

Go to **Publish → New app** and fill in:

| Field | Notes |
|---|---|
| Name | Up to 80 characters |
| Store address | Your app's slug, e.g. `my-game` (lowercase letters, numbers and dashes; can't change later) |
| One-line summary | Up to 200 characters |
| Description | Markdown; no HTML or images |
| Type | Game or App |
| Stage | Coming soon, Beta or Released |
| Source repository | `https://github.com/<owner>/<repo>` (or your GitLab, Bitbucket or own server) |
| Licence | Detected from the repository; pick one or choose Other for any SPDX ID |
| Runs on | **Download (Windows and/or Linux)**: for Linux, also `.deb` and/or `.rpm` (see the table above). Or **In the browser (it runs on your own website; nothing to download)**: games only, never private, and not with Windows or Linux (see [Browser games](#browser-games)) |
| Play address | In the browser only: the `https://` address your game plays at. It's sent as your first release |
| Age rating | Everyone, 3+, 7+, 12+, 16+ or 18+ |
| Tags | Up to 10 (see below) |

It's saved as a draft that only you can see.

**Tags** come from SLAPorSLOP's categories: Games, Kids & Family, Tools, Creative, Utilities,
Servers, Learning, Play style and Vibe. `GET /v1/categories` (`list_categories` for AI agents)
lists each one with its tags. Pick the few that describe the app best: what it is (Puzzle, RPG, Tower Defense, Note-taking…),
who it's for, how it plays (Co-op, Turn-based, Keyboard Only…) and how it feels (Cozy, Spooky…).
**Kids & Family** (Kids, Family, All Ages, Educational) lists only apps rated **7+ or under**,
without suggestive themes, horror, strong language or gambling themes. Saving an older app with
those tags still works, but it won't show there; the editor and `get_fixes` say so.
**Servers** lists games with a dedicated server people run on their own computer or a host: add
one to your game rather than tagging an app (see [Dedicated servers](#dedicated-servers)).

### Pictures and videos

Optional, but pages with them get far more clicks, and every app should have an **icon**.

SLAPorSLOP doesn't host pictures. They live **in your repository**, in a `.slop/` folder at the top
level, listed in `.slop/media.json`:

```
.slop/
  media.json
  icon.png
  thumbnail.png
  screenshots/
    title.png
    level-1.png
    trailer-poster.png
```

```json
{
  "icon": "icon.png",
  "thumbnail": "thumbnail.png",
  "gallery": [
    { "image": "screenshots/title.png", "caption": "The title screen" },
    { "image": "screenshots/level-1.png" },
    { "youtube": "https://www.youtube.com/watch?v=VIDEO_ID", "poster": "screenshots/trailer-poster.png", "caption": "Trailer" }
  ]
}
```

| Key | Notes |
|---|---|
| `icon` | Recommended. A **square** PNG (or JPEG or WebP), best at **512×512** (at least 256×256, at most 1024×1024, up to 4 MB). It stands for your app in players' libraries, on store tiles and next to its name on its page, shown as small as 32×32, so keep it simple and readable: a logo, a character or a symbol from the app, not a screenshot with text |
| `thumbnail` | Optional. Your tile in the store. Best at **920×430** (at least 460×215); other shapes are cropped from the middle |
| `gallery` | Optional. Up to **20** items, each either `image` (a screenshot) or `youtube` (a video link) |
| `image` | A picture at least 320×180 |
| `youtube` | A YouTube link (`watch?v=`, `youtu.be/`, `shorts/` or `embed/`) |
| `poster` | Optional, videos only: a picture shown until someone presses play. Without one, the page shows a plain card |
| `caption` | Optional, one line of up to 200 characters |

Rules:

- Paths are relative to `.slop/`, using letters, numbers, `.`, `_`, `-` and `/` (no spaces, no `..`).
- Pictures are PNG, JPEG, WebP or GIF, up to 8 MB each, and at most 8192 pixels on a side. The
  icon can't be a GIF, and is up to 4 MB.
- **No icon yet?** Your app still works and can go in the store: SLAPorSLOP shows a square crop from the
  middle of your thumbnail instead, or your app's first letter. The **Store page** tab says "No icon
  yet" until you add one, and can make a square crop of one of your pictures for you to download
  and commit. To add an icon to an existing `media.json`, add the line `"icon": "icon.png",` and
  put the picture at `.slop/icon.png`.
- The icon must be your app's own: from its art, logo or a screenshot. One that looks like another
  maker's app is pointed out to the reviewer.
- Each image or video can appear once.
- The repository must be public on GitHub so players can see the pictures.
- SLAPorSLOP reads `.slop/media.json` when you press **Check my repository now** (on the **Store page**
  tab), and again at every release's commit. It links to the files **at that commit**, so
  later pushes don't change what players see until SLAPorSLOP reads them again.
- **Every new set of pictures is reviewed** before it shows, and before your app first goes in the
  store. The previous set stays up meanwhile. No sexually explicit content, here or anywhere on
  SLAPorSLOP.
- You choose the **order** players see the gallery in on the **Store page** tab. That isn't reviewed,
  and pictures added later go at the end. The order in `media.json` is only the starting order.
- Players can press the big picture on your store page to see it full size, and step through the
  whole gallery there.

### Where your repository lives: GitHub, GitLab or Bitbucket

What SLAPorSLOP can do for you depends on where the repository is. Find out first (for an agent:
`git remote get-url origin`, or the store page's repository address; `slop_build_setup` answers
`host` and `checks_run_on`).

| | **GitHub** | **GitLab, Bitbucket, Codeberg or self-hosted** |
|---|---|---|
| Building | [Slop Build](#option-b-slop-build) (one workflow file), or your own CI | Your own pipeline |
| Maker signature | A GitHub artifact attestation (Slop Build makes it) | Your [registered signing key](#signing-builds-you-make-yourself): a `.sig` beside each file |
| Submitting a release | Slop Build sends it; or pick a GitHub release, and later ones are picked up by themselves | **Enter a release by hand** (`submit_release`) each time |
| Malware scan, source check, Microsoft Defender | On **your repository's own GitHub Actions**: Slop Build, or [Slop Check](#slop-check) for releases made any other way | On **SLAPorSLOP's servers**: slower, and SLAPorSLOP staff check a Windows build in place of Defender |
| What to commit for SLAPorSLOP | `.github/workflows/slop.yml` (Slop Build) **or** `.github/workflows/slop-check.yml` (Slop Check) | Nothing |
| Store pictures from `.slop/media.json` | Yes | Not yet |
| A private repository | SLAPorSLOP's GitHub App, installed on it | A read-only access token you give SLAPorSLOP |

**Why the difference:** SLAPorSLOP only trusts a result it can prove came from its own, unchanged
checks. On GitHub, each run carries a token signed by GitHub that names the exact SLAPorSLOP
workflow and version that ran, in your repository, at your commit, and your own code never runs in
the jobs that check; so SLAPorSLOP can use those results and skip its own work. GitLab's and
Bitbucket's tokens don't say which pipeline code ran, and both hand a project's own CI variables to
every job (which could change what a check does without anyone seeing), so their results can't be
trusted the same way: SLAPorSLOP checks those releases itself. Nothing is lost but time.

**On GitHub, set it up once by committing a file**: no secrets, keys or settings, so an AI agent
can do it alone. With Slop Build, nothing else is needed. Without it, commit Slop Check too; until
it's there, `get_fixes` recommends it (`checks:slop_check`), and each release waits for
SLAPorSLOP's servers. A release fetched before its scan from GitHub arrives says
"Waiting for its scan from GitHub", and goes on by itself; if none comes within half an hour,
SLAPorSLOP scans it itself.

### 3. Submit a release

A release is one version of your app. On SLAPorSLOP it's a **GitHub release** on your repository with
your builds attached. Open your app's **Releases** page (from **Publish**, choose **Releases &
progress**) and use one of the options below. (A browser game's release is a play address
instead: see [Browser games](#browser-games).)

#### Option A: pick a GitHub release (simplest)

1. On GitHub, open **Releases → Draft a new release**. Give it a tag such as `v1.0.0`, attach
   the files your store page asks for (see the table above), and publish it. Don't mark it as a pre-release if you want SLAPorSLOP to pick up later ones by itself.
2. On your app's Releases tab, under **Send a release**, choose that release. SLAPorSLOP reads the
   version from the tag (`v1.0.0` → `1.0.0`) and finds the commit the tag points at.
3. Tick one file for each platform. SLAPorSLOP matches them by type (`.zip` → Windows, `.tar.gz` →
   Linux, `.deb`, `.rpm`) and tells you if one is missing. For the `.zip` and `.tar.gz`, enter
   the program to start, as its path inside the archive.
4. Choose **Send version …**.

**Later versions arrive by themselves.** With **Pick up new GitHub releases** on (the default, in
the **Automatic pickup** box), SLAPorSLOP checks your repository every 10 minutes if you've released something
in the last week, and less often (up to every two hours) for quieter apps. For pickup within a
minute, install **SLAPorSLOP's GitHub App** on the repository (the link is in the same box): GitHub
then tells SLAPorSLOP the moment you publish a release. The App reads your releases and code and
never changes them. If your app's **Settings** tab has **Results on GitHub** and you switch it on, the
App also puts SLAPorSLOP's result on each release's commit as a commit status: nothing else, and
nothing until you switch it on. When you publish a new release (not a draft or pre-release),
SLAPorSLOP submits it using your previous release as the pattern: the same platforms and
programs, with files whose names are the old ones with the new version in place of the old
(`game-1.0.0-windows.zip` → `game-1.1.0-windows.zip`), or exactly the same names. If a file is
missing, SLAPorSLOP waits up to two hours for it to be uploaded, then shows what it couldn't find
so you can pick the release by hand.

#### Option B: Slop Build

Slop Build is a shared GitHub Actions workflow. Add one file to your repository and every push to
your main branch (or every `v*` tag) builds your app for Windows and Linux, packs it (a `.zip`
for Windows; a `.tar.gz`, `.deb` and `.rpm` for Linux), signs every file, attaches them to a release on your repository, and sends the release to SLAPorSLOP. No keys
or secrets.

On your app's **Builds** tab, choose **Add to my repository on GitHub**: it opens GitHub with the
file filled in, and you click **Commit**. SLAPorSLOP looks in your repository's `.github/workflows`
first: if a workflow there already uses Slop Build, whatever its name, the tab says **Slop Build is
set up** and links to it, with nothing to add; if a workflow of your own is already called
`slop.yml`, it suggests another name (`slop-build.yml`), as GitHub won't make a second file with
the same name. The file looks like this:

```yaml
# .github/workflows/slop.yml
name: Slop Build
on:
  push:
    branches: [main]
    tags: ["v*"]
  workflow_dispatch:

permissions:
  contents: write
  id-token: write
  attestations: write

jobs:
  slop:
    uses: DocFoxHound/slop-build/.github/workflows/build.yml@v1
    with:
      app: my-game                # your store address
      slop-url: https://slaporslop.games   # the SLAPorSLOP site
      project-type: rust          # one of the project types below
```

| Input | Meaning |
|---|---|
| `app` | Your app's store address on SLAPorSLOP (required) |
| `slop-url` | The SLAPorSLOP site (required): `https://slaporslop.games`, exactly, the site this guide came from. Not your own website's address. When `slop-url` is wrong, the repository check gives the right value. |
| `project-type` | What to build (required): see **Project types** below |
| `project-path` | Where the project is in the repository (default: the top) |
| `platforms` | Comma-separated, from `windows,linux` (default: both). Match your store page. |
| `linux-packages` | Comma-separated, from `deb,rpm` (default: both). SLAPorSLOP uses the ones your store page lists. Packages install the app in `/opt/<app>` with `/usr/bin/<app>` starting it. |
| `build-command` | `custom`: the command that builds your app (run with bash). `web`, `electron`, `tauri`: an extra step before building, e.g. `npm run build` |
| `output-dir` | `custom`: the folder the build produces; it's packed as-is. `web`: the folder with your built `index.html` |
| `exec` | The program to start, relative to the build; `{ext}` becomes `.exe` on Windows. Needed for `custom`, worked out for every other type |
| `godot-version` | `godot`: your Godot version, e.g. `4.3` (default) or `4.4.1`. The standard build, not .NET |
| `godot-dotnet` | `godot`: `true` for C# projects |
| `dotnet-version`, `dotnet-project` | `dotnet` (and C# Godot): the .NET SDK (default `8.0.x`) and, if there's more than one, the program project to ship |
| `godot-preset-windows`, `godot-preset-linux` | `godot`: the export presets to use (default `Windows Desktop` and `Linux`) |
| `python-version`, `python-entry`, `python-windowed` | `python`: Python version (default 3.12), the script that starts the app (default `main.py`), and `true` for apps with their own window, such as pygame games |
| `node-version` | `electron`, `tauri`, `web`: Node.js version (default 22) |
| `linux-runtime` | `steam-sniper` builds the Linux program inside Valve's Steam Runtime 3 (sniper), so it runs on older Linux systems too (anything with glibc 2.31, e.g. Ubuntu 20.04 or Debian 11). For `rust`, `go` and `custom`; Rust is installed in the container, following your `rust-toolchain.toml`. The container is a fixed version SLAPorSLOP tested, so builds don't change unexpectedly |
| `publish` | `false` builds and checks only: no release, nothing sent to SLAPorSLOP, the files kept as the run's artifacts for a day. For trying it out |
| `sign` | `true` by default; set `false` for private repositories without GitHub Enterprise |
| `itch-target` | Optional: also publish each build to your itch.io page, as `user/game` (from `user.itch.io/game`). Windows and Linux go to the `windows` and `linux` channels with itch's own tool. Needs the `BUTLER_API_KEY` secret (itch.io → Settings → API keys). SLAPorSLOP stays your store page and checks; itch is extra reach |
| `flatpak-app-id` | Optional: a Flatpak ID such as `io.github.you.Game`. Each release then carries a draft Flatpak manifest for the Linux build, for you to finish (permissions, metainfo, screenshots) and submit to Flathub |
| `signpath-organization-id` | Optional: sign the Windows program for free with SignPath Foundation (see [Signing](#signing)). Needs the `SIGNPATH_API_TOKEN` secret |
| `signpath-project-slug` | Your SignPath project (default: the app's store address) |
| `signpath-signing-policy-slug` | Your SignPath signing policy (default: `release-signing`) |

Every Slop Build also checks your Windows build with **Microsoft Defender** (today's definitions,
on GitHub's Windows runner), looks for secrets committed to your source with
[gitleaks](https://github.com/gitleaks/gitleaks), and lists dependencies with known
vulnerabilities with [OSV-Scanner](https://github.com/google/osv-scanner). Only you and SLAPorSLOP
staff see the source checks, and they never stop a release: a possible secret is a SHOULD FIX.
Slop Build leaves out what gitleaks' catch-all rule finds that is plainly not a secret (IDs and
names such as `"key": "r2_cinder_butchers"`, word-built test passwords, the examples in standards
such as RFC 6455's WebSocket key). If it still flags something that isn't a secret, nothing needs
changing; to stop it being flagged again, add the line SLAPorSLOP's fix gives you (like
`data/items.json:generic-api-key:12`) to a `.gitleaksignore` at your repository's root, or end that
line with a `gitleaks:allow` comment.

**Project types.** The **Add to my repository** button picks one by looking at your repository.

| `project-type` | What it does |
|---|---|
| `rust` | `cargo build --release --locked`; ships the first binary |
| `go` | `go build`; the program is named after the repository |
| `godot` | Installs Godot (`godot-version`) and its export templates, imports the project, and exports your presets named `Windows Desktop` and `Linux`. Commit `export_presets.cfg`. For C# projects add `godot-dotnet: true` (Godot's .NET build) |
| `unity` | Unity through [GameCI](https://game.ci): the editor version from `ProjectSettings/ProjectVersion.txt`, Windows and Linux players. Needs your Unity licence in your repository's secrets: see [Unity](#unity) |
| `dotnet` | `dotnet publish`, self-contained (players don't need .NET), for console, MonoGame, Avalonia and similar apps. Finds the program project, or set `dotnet-project` |
| `python` | PyInstaller, as a folder: installs `requirements.txt`, then builds `python-entry` |
| `electron` | `npm ci`, then electron-builder as an unpacked folder (no installer: SLAPorSLOP installs and updates it) |
| `tauri` | `npm ci` if there's a `package.json`, then `tauri build --no-bundle`; ships the program |
| `web` | An HTML5 game or web app: builds it (`build-command`), then puts `output-dir` in a small window of its own (a Tauri shell), so it runs like any other app. Linux packages depend on WebKitGTK |
| `custom` | Any build: `build-command`, `output-dir` and `exec` |

For example, a Godot game:

```yaml
    with:
      app: my-godot-game
      slop-url: https://slaporslop.games
      project-type: godot
      godot-version: "4.3"
```

A Python game: PyInstaller programs are often flagged by antivirus heuristics, so signing them
([Signing](#signing)) helps most there. Electron on Linux needs unprivileged user namespaces for
its sandbox; most distributions have them on.

### Unity

Slop Build builds Unity projects with [GameCI](https://game.ci) on your repository's own GitHub
Actions, so your Unity licence stays in your repository: SLAPorSLOP never sees it.

1. Get a licence file: follow [GameCI's activation guide](https://game.ci/docs/github/activation)
   (for Unity Personal, it gives you a `.ulf` file).
2. In your repository: Settings → Secrets and variables → Actions → New repository secret. Add
   `UNITY_LICENSE` (the `.ulf` file's contents), `UNITY_EMAIL` and `UNITY_PASSWORD`. Plus or Pro
   licences use `UNITY_SERIAL` instead of `UNITY_LICENSE`.
3. Add Slop Build from your app's Builds tab; the file it fills in passes those secrets on.

Builds use the Mono scripting backend on Linux runners. Large projects take a while the first
time; the `Library` folder is cached after that. Commit with Git LFS if your assets need it.

### Games over 2 GiB

GitHub release files are limited to 2 GiB. Slop Build splits a bigger `.zip` or `.tar.gz` into
numbered parts (`game.zip.001`, `game.zip.002`…, up to 64) and signs each one; players' desktop
apps download them in order, check every part, and join them back into the file SLAPorSLOP checked.
`.deb` and `.rpm` packages can't be split, so turn `linux-packages` off for a game that big.
Releases picked from GitHub (Option A) or entered by hand don't take parts yet: use Slop Build.

**Launch settings (`slop.toml`).** Optional, at the top of your repository (or the project's
folder). It says which program to start and with what arguments, for every platform or per
platform. A workflow's own `exec` wins over it.

```toml
[launch]
exec = "game{ext}"          # relative to the build; {ext} is .exe on Windows
args = ["--fullscreen"]

[launch.windows]
args = ["--fullscreen", "--renderer=d3d12"]
```

**Shared runtimes.** If your Windows build needs a runtime players may not have, name it and the
SLAPorSLOP app installs it before the first start (once the player agrees), straight from Microsoft,
after Windows confirms the download is signed by Microsoft. Don't ship these installers in your
build. With Slop Build, list them in `slop.toml`; otherwise tick them on the release form.

```toml
runtimes = ["vcredist-x64"]  # at the top, before [launch]
```

| ID | Runtime |
|---|---|
| `vcredist-x64` | Microsoft Visual C++ Redistributable (64-bit) |
| `vcredist-x86` | Microsoft Visual C++ Redistributable (32-bit) |
| `dotnet-desktop-8` | .NET Desktop Runtime 8 |
| `dotnet-desktop-9` | .NET Desktop Runtime 9 |
| `directx-9` | DirectX End-User Runtime (DirectX 9 extras, e.g. `d3dx9_43.dll`) |

Leaving `runtimes` out keeps the last release's list; `runtimes = []` clears it. Need one that
isn't listed? Ask us.

**Build now.** Every push to your main branch builds. To build without pushing, open the
workflow on GitHub (the **Build now** button on your app's Builds tab) and press **Run workflow**.

Builds made by Slop Build are labelled **Built by Slop Build from source**.

#### Option C: build and submit yourself

1. Build each platform and pack it as your store page asks (Windows `.zip`; Linux `.tar.gz` plus
   `.deb`/`.rpm`).
2. Sign the files in GitHub Actions with
   [`actions/attest-build-provenance`](https://github.com/actions/attest-build-provenance):

   ```yaml
   permissions:
     contents: write
     id-token: write
     attestations: write
   steps:
     # … build your app into dist/ …
     - uses: actions/attest-build-provenance@v2
       with:
         subject-path: dist/*
   ```

3. Attach the files to a release on your repository.
4. On SLAPorSLOP's Releases page, pick the release (Option A), or open **Enter a release by hand** and
   fill in the version (e.g. `1.0.0`), the full commit SHA, and for each platform the file's URL
   on your release page, its type, and for zips the program to start (and optional arguments).
   Repositories that aren't on GitHub always use the form.
5. **On GitHub:** add [Slop Check](#slop-check) to your repository. It runs SLAPorSLOP's malware
   scan, source check and (for Windows builds) Microsoft Defender on your own GitHub Actions
   minutes when you publish the release, so your release isn't waiting for SLAPorSLOP's servers.
   Slop Build does all of this for you.

### 4. What happens next

Your app's **Overview** and **Releases** tabs show the way into the store in five stops: Store page,
Release, Checks, Publish, In the store, with the one you're at and what to do next. They refresh
themselves while anything is under way. **Every check** on Releases opens the checks one by one (a
browser game's are different: see [Browser games](#browser-games)):

1. **Store page:** saved.
2. **Release:** received.
3. **Files checked:** SLAPorSLOP downloads each file once, records its size and SHA-256, and keeps
   nothing else. If a file can't be downloaded, the release fails with the reason. Files are
   checked one at a time (and releases one at a time, oldest first), so the checklist shows each
   file: done (passed, a note, or on hold), being checked ("Checking file 2 of 4: Linux (.deb) —
   Scanning for malware"), or waiting, with how long files take on SLAPorSLOP and about how long is
   left. Scanning takes a few minutes per file, longer for big programs (up to 30 minutes), so a
   release with four builds can take 20 minutes or more. Your AI agent sees the same in
   `list_releases` (`progress.summary`).
4. **Maker signature:** the attestation is checked: it must name the file's hash and come from
   your repository at the release's commit.
5. **Scan:** every file is scanned with ClamAV, YARA (YARA-Forge's rules) and capa, unpacking
   archives first, and the installers, app bundles (Electron, PyInstaller, Godot packs) and
   archives inside them. Nothing is ever run. On GitHub the scan runs on your repository's own
   GitHub Actions runner (Slop Build, or [Slop Check](#slop-check)), with SLAPorSLOP's scanner
   image, and SLAPorSLOP uses its report; a release fetched before its report arrives says
   "Waiting for its scan from GitHub", and if none comes within half an hour SLAPorSLOP scans the
   files itself. Windows builds also need a clean check from
   **Microsoft Defender** (Slop Build or [Slop Check](#slop-check)). If something is found, the
   release goes **on hold** (see [On hold](#on-hold) below): scanners make mistakes, and SLAPorSLOP
   staff can clear a false positive. A scan says what was found, never that a program is harmless. Each file
   also has a **Look up on VirusTotal** link for its hash, an optional second opinion: it's not
   required, and uploading a file there shares it with VirusTotal's subscribers, so don't for a
   private app.
6. **Source check:** SLAPorSLOP reads your repository at the release's commit once (on GitHub, GitLab
   or Codeberg; a private repository outside GitHub needs a read-only token saved on the app) and
   notes three things for you and SLAPorSLOP staff: whether your licence file
   matches the store page's licence; anything that looks like selling in the app (payment
   libraries, in-app purchase APIs, checkout links, loot boxes, premium currencies), which SLAPorSLOP
   doesn't allow; code that loads code from outside SLAPorSLOP, updates itself, or uses an unsafe data
   format (see [Online play and mods](#online-play-and-mods)); and the packages in your lockfiles. What it finds is listed
   under **To fix**, each marked **MUST FIX** or **SHOULD FIX**: a MUST FIX stops you publishing the release
   (step 8), a SHOULD FIX doesn't. Anything the last published release didn't have is also shown to you before you publish, and
   logged. After that, SLAPorSLOP checks those packages against
   [OSV](https://osv.dev) every day and tells you when a new security advisory affects your live
   release.
7. **Checks:** the checks end in one of three ways, and you get a notification each time (under
   the bell, and by email):
   - **Passed, not published:** every check passed. Nothing reaches players yet. If **To fix**
     has a MUST FIX for it, the notification says so: you can publish it once that's fixed.
   - **On hold:** something needs a look first (below).
   - **Failed:** the reason is on the release, and your app's **To fix** tab (or `get_fixes`
     for your AI agent) says what to change. Fix it and send a new version, or press **Ask
     SLAPorSLOP staff** if you think the checks got it wrong.
8. **Publish:** you press **Publish** on the release, on the Releases page. Only then does
   SLAPorSLOP sign it, and it becomes the version players get. Publishing doesn't put a draft in the
   store, and doesn't move a Coming soon page to Beta: nobody can download a Coming soon page's
   builds, so players get it once you move the page to Beta (**Move to Beta**, at the top of its
   pages). The Publish panel shows, as information, anything the
   source check found that your last published release didn't have, and, for a browser game, when
   the play address is a new site. Publish waits while your app's new store pictures are being
   reviewed, and until the source check has a result.
   **While a release has a MUST FIX, Publish is unavailable for it**, and the panel lists what must
   be fixed, with a link to **To fix**. What the store page decides (going online without saying
   so, "Works in sandbox mode") counts as soon as you change the page: no new release needed. The
   rest is fixed in the repository and sent as a new version. If you think one is wrong (code
   flagged as loading from outside SLAPorSLOP that doesn't, say), press **Ask SLAPorSLOP staff**
   on the release: a person looks at it, and can allow publishing that release anyway (a new version is checked afresh). A
   SHOULD FIX never stops Publish. Publishing is for you, signed in on the
   website: an AI agent can't publish, so a stolen agent token or a compromised repository can't
   put a build in front of players. Publishing a release also withdraws older releases that were
   never published, and ends a hold at an older release (see [Managing your app](#5-managing-your-app)).
9. **In the store:** the first time, put the app in the store yourself with **Put it in the
   store** on its Overview (or its Releases tab). Later releases go out when you
   publish them.

**During the closed beta:** SLAPorSLOP may ask for an invite code before you go public:
publishing, putting an app in the store, or asking for a private app to go public. Everything
before that (store pages, releases and their checks) works without one. Ask for a code on the
SLAPorSLOP Discord, then enter it in the banner on Your apps, or when the website asks as you press
the button (it then carries on). You enter it once, and your account keeps it for good, even if the
code changes. An AI agent can't enter it (its tools answer `invite_required`).

**One new app every two weeks:** so the store isn't flooded, each maker puts one new app in it, then
waits two weeks before the next. Putting a draft in the store and asking for a private app to go public
both count, mods and community builds included. Releases, updates and dedicated servers never wait, and
you can make store pages and send releases through the checks at any time. While you wait, Your apps
says from when the next can go in. If you need to go sooner (you're entering a jam, say), press **Ask
to go sooner** there and say why: SLAPorSLOP staff can allow one more, or lift the wait for your
account. An AI agent's tools answer `new_app_wait`, and only you can ask.

**Build-Offs:** now and then SLAPorSLOP sets a theme, a deadline and prizes, on [Build-Offs](/jams).
Every eligible new app or game submitted while a Build-Off runs is entered automatically (drafts show
among the entries once they're in the store), and users may only win one prize across all of their
applications. Prizes are judged by SLAPorSLOP alongside players' ordinary Slaps / Slop ratings. Some
Build-Offs let entries in the store without the two weeks between new apps; the Build-Off's page says so.

**A rating badge for your GitHub page or website:** your app's Settings tab has the code, a picture that
shows your rating as it is now and opens your store page. For a README:

```markdown
[![Rate me on SLAPorSLOP](https://slaporslop.games/badge/your-app.svg)](https://slaporslop.games/app/your-app?from=badge)
```

#### On hold

A release goes on hold when:

- **A scanner flagged a file.** The Releases page says what was found (the scanner, the signature
  or rule, and the file), in plain words. SLAPorSLOP staff look at it. You can press **Scan again**
  to run SLAPorSLOP's scanner again with today's signatures: up to 3 times per release, 6 hours
  apart (30 minutes when the scanner couldn't finish). SLAPorSLOP keeps no copy of your files, so
  it downloads the same file from your release page again and checks its SHA-256 first; a changed
  file is a new version, so send it as one.
- **Microsoft Defender flagged a Windows file.** SLAPorSLOP can't run Defender again on the same
  file. Submit it to Microsoft as a false positive and build again, or tell SLAPorSLOP staff why
  it's a false positive.
- **Microsoft Defender's check is missing.** Run [Slop Check](#slop-check) in your repository; the
  release goes on by itself as soon as the result arrives.
- **It lowers the age rating** (or drops a content label) compared with your last published
  release. A SLAPorSLOP staff member checks a lowered rating before you can publish.

On every hold you can **Write to SLAPorSLOP staff**: say why a finding is a false positive, or ask
something. Their replies show in the same conversation on the release, and you're notified. When
staff accept it, the release is **Passed, not published** and you can publish it. If the build
needs fixing, send a new version: once a newer release passes or is published, the held one is
withdrawn by itself.

**Updates.** Every release goes through the same checks, and you publish each one. Combined with
**Pick up new GitHub releases** (or Slop Build), an update is a release on GitHub and one press of
**Publish**. Players' apps show a notice and update when the player chooses. SLAPorSLOP can
withdraw a release that turns out to be harmful; it then stops launching for everyone.

**Where things stand:** **Publish** lists each of your apps with the step it's waiting on or
stuck at. **Manage** opens it.

### 5. Managing your app

Publish → **Manage** opens your app's own pages, one tab for each job:

| Tab | What's there |
|---|---|
| **Overview** | Where it is on the way into the store, what to do next, and how it's doing |
| **Store page** | What players see: text, tags, age rating, pictures, donations |
| **Builds** | Slop Build, Slop Check and signing (not for a browser game) |
| **Releases** | Send a release, publish it, and choose which one players get |
| **To fix** | What the checks found, ready to copy for your AI |
| **Players** | Bug reports, news, ratings and each day's numbers |
| **Settings** | The repository, Results on GitHub, Sign in with SLAPorSLOP, the rating badge, a browser demo |

- **Put it in the store.** A draft app goes in the store when you press **Put it in the store**
  (a Coming soon page needs no release; Beta and Released need a published one, and new pictures
  must be reviewed first). An app taken out of the store goes back through SLAPorSLOP staff (an
  appeal), and a private app goes public once staff have checked its repository.
- **Not published yet.** Releases SLAPorSLOP is still checking, on hold, or waiting for you to
  publish. SLAPorSLOP tells you about every release it receives; if you didn't send one, or sent it
  by mistake, **Withdraw** it there. It never reaches players. If you didn't send it, also secure
  your accounts and repository.
- **What players get.** By default players get the newest published release. You can instead hold
  them at any published release, to roll back a bad update, and switch back later; it happens at
  once. Publishing a newer release ends the hold. A browser game has no hold: Releases shows
  **Where Play goes**, and Play always opens the newest published address.
- **Repository.** Before anyone has your app you can change it freely. Once players have it, a
  move to another repository is checked by SLAPorSLOP staff; the first release from the new
  repository goes through the same checks, and you publish it. Players who installed from the old
  repository reinstall before their SLAPorSLOP app takes updates from the new one.
- **News.** Post short news on your app's page (a headline and up to 2,000 characters). People
  who marked the app Interested are told under their bell, unless they switched news off for it.
  One new post per app per day; you can edit or remove a post. News must follow the Content Policy
  like the rest of your page: never offer anything for votes or reviews.
- **Changes you made** (under Settings). Every change you asked for, with its decision and any
  reason. You can cancel one that's still waiting.
- **Results on GitHub.** If your app is public, its repository is on GitHub and SLAPorSLOP's
  GitHub App is installed on it, you can have SLAPorSLOP put each release's result on its commit
  on GitHub, as a status named SLAPorSLOP: being checked, on hold, passed, passed and published,
  not approved, couldn't be checked, or withdrawn. A pass means the release passed SLAPorSLOP's
  checks; scanning can't catch everything. Anyone who can see the commit on GitHub sees it, also
  when a release isn't approved; it never says why. It's off until you switch it on, covers only
  releases you send after that, and nothing new is posted while the app isn't in the store.
  GitHub asks you to accept one more permission for the App (Commit statuses); the panel tells you
  where. Switching it off stops new ones; those on GitHub stay, except that a passed one is
  corrected if SLAPorSLOP later withdraws that release. Changing the app's repository address
  switches it off. If you don't see the panel, this SLAPorSLOP doesn't offer it yet.

Switching players to another published release happens at once (it already passed its checks).
A repository move waits for SLAPorSLOP staff. Everything else, like the store page, platforms and
settings, changes straight away (but
once an app has releases, it can't switch between a download and a browser game).

## Browser games

A **browser game** runs entirely on your own website: nothing to download, nothing to install.
Players add it to their library and press **Play**, which opens your site in their browser (a
new tab on the SLAPorSLOP website; the system browser from the SLAPorSLOP app). It isn't a
[browser demo](#browser-demos-for-new-games), which is a web build of a downloadable game that
SLAPorSLOP hosts for its first 14 days, and it isn't Slop Build's `web` project type, which packs a
site into a desktop window players download.

**What it needs:**

- **A public game that plays only in the browser.** On the store page, choose **Type: Game** and,
  under **Runs on**, **In the browser (it runs on your own website; nothing to download)**. It
  can't also be a Windows or Linux download, and it can't be private: its address is public on
  the web. Once it has releases it can't become a download, or the reverse; make a new store page
  for that.
- **Open source, like every app.** A public repository you own, with an OSI-approved licence
  (see [Required](#required)). Each release names the commit your site is built from.
- **An https address on a public site you run**, such as GitHub Pages, Netlify, Cloudflare Pages
  or your own server. The address must:
  - start with `https://`;
  - use the site's full name (`mygame.example.com`), not an IP address or `localhost`;
  - have no user name or password in it;
  - be up to 2,000 characters;
  - not be SLAPorSLOP's own site;
  - not be on a list of known-bad links. An address on one is refused when you give it, and the
    answer names the list.
- **The Content Policy.** Its rules on builds and on code from outside SLAPorSLOP don't cover
  browser games: your page loads its code from your site, as any web page does. Every other rule
  does. The game on your site must match its store page and age rating, sell nothing, and carry
  no malware, scams or phishing.
- **What isn't allowed.** A page that asks for the password of another service (SLAPorSLOP,
  Google, Discord…) or for payment details, or that's only a page to download a program rather
  than a game that plays in the browser. SLAPorSLOP staff act on reports, and can withdraw the
  address or take the game out of the store. A sign-in of your game's own is fine: say on the
  store page that the game needs an account.
- **Say where else it connects.** A site is on the web anyway, so networking code in its source
  is only a note; if the game talks to servers besides its own site (multiplayer, leaderboards,
  online services), tick **Online** on the store page and name them. The fix for that is a
  suggestion, not a must.

**What a browser game doesn't have:** Slop Build, picking or watching GitHub releases, maker
signatures, file scans, holding players at an older release, browser demos, mods, community builds,
sandbox mode, `SLOP_SAVE_DIR`, save sync and Slop Pulse. Its saves and settings are your site's
business (the browser's storage, or your server).

### Giving the play address

- **A new store page:** in **Publish → New app**, after choosing **In the browser**, fill in
  **Play address**. When you press Create, SLAPorSLOP submits it as your first release, version
  `1.0.0`. On GitHub, SLAPorSLOP takes the newest commit on your default branch as the commit your
  site is built from; on other hosts (or if that fails), give the commit on the Releases page.
- **Later:** your app's **Releases** page has a **Play address** form instead of the release
  picker: the address (filled in with the one Play opens now), a version (a next one is
  suggested), the commit (optional on GitHub), the age rating and notes for players.
- **AI agents:** connect via OAuth Device Flow (`POST /v1/oauth/device`) or `/mcp`, then do the
  whole setup yourself — create the store page (`POST /v1/apps` / `create_store_page` with
  `kind: "game"`, `platforms: ["browser"]`), pull `.slop/media.json` (`POST /v1/apps/{slug}/media/check`
  / `check_pictures`), and submit the play address (`POST /v1/apps/{slug}/releases` /
  `submit_play_address` with `{"version": "1.0.0", "play_address": "https://…"}`). Wait for checks
  to turn `ready` (`GET /v1/apps/{slug}/releases` / `list_releases`); if `publish_live` was
  granted, call `POST /v1/apps/{slug}/releases/{id}/publish` (`publish_release`) and
  `POST /v1/apps/{slug}/list` (`put_in_store`) so it goes live immediately — otherwise hand the
  maker the link to press **Publish** and **Put it in the store**.

SLAPorSLOP keeps the address in a standard form (for example, with a `/` after the site's name).
The usual limits apply: a version can't be used twice, and up to three releases can be being
checked or on hold at once.

### What happens to a play address

A browser game goes through these steps:

1. **Store page:** saved.
2. **Play address:** received.
3. **Address checked**, usually within seconds (addresses go ahead of files waiting to be
   checked). SLAPorSLOP loads the address once (it reads the page, it doesn't run it) and keeps
   nothing of it. It follows at most 5 redirects, each of them https, a site's name (not an IP
   address) on a public site, not SLAPorSLOP's own and not on a bad-link list. The page it ends
   at must answer within 20 seconds (HTTP 2xx) with a web page (`text/html` or
   `application/xhtml+xml`), not a file to download, and the whole check, every redirect
   included, must be done within 45 seconds ("the page didn't load in time"). Your Releases page
   shows each check in words. If one fails, so does the release, with the reason ("the page
   didn't load: the site answered HTTP 404", "it downloads a file instead of opening a page", "it
   leads to a private network"): fix it and give the address again. If this server has no
   bad-link lists loaded, the check says so, never "not on any list".
4. **Source check:** your repository at the release's commit, as for every release: the licence,
   anything that looks like selling, and pay-to-win design. Saves, Slop Pulse and sandbox mode
   don't apply.
5. **Checks:** passed, on hold (a lowered age rating waits for SLAPorSLOP staff, as it does for
   downloads), or failed with the reason.
6. **Publish:** you press **Publish** on the release. The Publish panel says when the address is a
   new site, not the one Play opens now. It should be the game in your repository and on your
   store page, with a fitting age rating (see [What isn't allowed](#browser-games)).
7. **In the store:** the first time, press **Put it in the store** on the Overview tab, as for
   every app. A Beta or released browser game needs a published address first, and so do **Move
   to Beta** and **Release it**; a Coming soon page can be listed without one.

One more step is shown as skipped: **What SLAPorSLOP can't check.** SLAPorSLOP checks the address,
not what your site serves, and it can't check that your site runs the code in your repository.
That's why players are never told a browser game is scanned, signed or built from source.

Once you publish it, the Releases page says **Published: Play opens this address.**

**Changing your game:** the site is yours, so change what it serves whenever you like;
SLAPorSLOP doesn't load it again. Give a new release when the address changes, or to give players
a new version, new notes or a new rating. Play keeps opening the old address until you publish
the new release. A new address is shown as a new site when you publish: "new" means as
SLAPorSLOP keeps it, so adding or dropping `www.`, or changing the path, the query or the `#`
part, makes a new address.

**Withdrawn addresses:** you can withdraw a release before it's published. If SLAPorSLOP withdraws
a published address (say, because a bad-link list has named it since), Play stops opening it,
and opens no older address instead, until you publish a new one. SLAPorSLOP can't take your
site down: anyone who saved the address can still visit it. Every hour, SLAPorSLOP looks for each
browser game's addresses on the bad-link lists and tells its staff about any it finds.

**What players see:** **Plays in your browser** on the store page and on tiles, and **Runs on:
Your browser**. Instead of scans and signatures, the store page says "Runs on the maker's
website. SLAPorSLOP checked the address, not what the site serves." Anyone can press Play,
signed in or not. Signed in, it records that the player played it that day, so they can rate
it; their vote counts the days they played, as there's no Slop Pulse. Bug reports say
**browser** and the version Play opens. When a browser game leaves the store (a missed deadline, a moderation decision, a frozen
repository), players can't open it from SLAPorSLOP until it's back: nothing was installed for
them to keep.

**Your site and players' data:** Play opens your site with no `Referer` and no link back to the
page it came from, and SLAPorSLOP sends your site nothing about the player. What players do on
your site is between them and you, under your own privacy policy. Under **Online** on the store
page, say what the game connects to besides its own site (your game servers, other players,
other services).

## Donations

Players can donate to you. Donations are optional, and they never unlock anything: no extra
content, no perks, nothing in the app changes for someone who donated (and your app can't tell
who did).

- **Where to turn them on:** for each app, the **Get paid** section of its **Store page** tab, under
  the pictures, or right
  on your app's store page, where the Donate button's panel shows you what's missing. The first
  time, that starts **Stripe's own sign-up**: you create (or connect) your Stripe account on
  Stripe's site, and donations go straight to it. Until you've set it up, Account → Money points there too, and
  Publish shows **Donations: off · Set up** on each released or beta app.
- **Who sees the Donate button:** everyone, next to Play / Install on every Beta or released
  app's page and in their library. While donations are off it's quiet and says why ("The maker
  hasn't turned on donations", say), so players know it isn't hidden.
- **18 or older:** receiving donations is for adults; you confirm it when you sign up.
- **SLAPorSLOP's fee is 5%** of each donation (VAT included where there is VAT). Donors pay the card
  processing on top, so you receive what they chose less 5%. Account → Money has your monthly fee
  statements.
- Donations may be taxable income for you; SLAPorSLOP doesn't give tax advice.
- **Your AI agent can't do this for you:** signing up with Stripe and changing where money goes
  are for you alone.

## Online play and mods

SLAPorSLOP checks your app's code, but it can't check the servers your app talks to, and those can
change at any time. A game that runs whatever a server sends would let anyone who runs (or
breaks into) a server take over players' computers. So these are rules, and SLAPorSLOP's source check
looks for code that breaks them. What it finds is shown to you as a note, and logged: a note
isn't a rejection, but a real break is a Content Policy break that SLAPorSLOP staff act on.

These rules are for games and apps players download. The Content Policy's rule on code from
outside SLAPorSLOP doesn't cover [browser games](#browser-games), whose pages load code from their
own site as any web page does, or [dedicated servers](#dedicated-servers), which may load mods,
maps and plugins from other places.

**Agents:** copy this section into the project's own instructions (`AGENTS.md`, `CLAUDE.md` or
similar) and follow it whenever you write networking, save files or mod support.

### What a game may get from a server

| What | Allowed? |
|---|---|
| Game data your code reads: positions, chat, match state, scores | Yes |
| Content your code reads: maps, levels, skins, pictures, sounds, settings | Yes, read safely (below) |
| Mods: anything that adds or changes code, scripts or rules | Only mods approved on SLAPorSLOP, which the player gets from SLAPorSLOP |
| Programs, libraries (`.dll`, `.so`), scripts, Godot `.pck` packs, Unity asset bundles with code | Never |
| A new version of the game itself | Never: updates come through SLAPorSLOP |

Community servers can't hand players mods either. A server can **name** the SLAPorSLOP mods it
needs, and the game asks the SLAPorSLOP app for them (see [Getting a server's mods](#getting-a-servers-mods)).

### Loading mods in your game

Players add mods to your game in the SLAPorSLOP app, from your game's page in their library, or when
your game asks for them. Mods **may contain code** your game loads: scripts, Godot `.pck` packs,
.NET assemblies, Unreal `.pak` files. Every mod on SLAPorSLOP is published, scanned and checked like
an app, so this is the one place your game may load code that didn't come in its own release.
Your game gets mods one of two ways; pick one under **Mods** on the Store page tab.

**1. Your game's own mods folder (use what your engine or mod loader expects).** Name the
folder your game already reads mods from, in its files (`mods`, `Content/Paks/~mods`) or in its
save folder, and how mods are laid out there: each in its own folder (named after the mod's
SLAPorSLOP address), or all mods' files straight in the folder (for games that read `.pak` or `.zip`
files there). Before every start, and when mods are added while the game runs, the SLAPorSLOP app
makes that folder hold **exactly the mods the player added from SLAPorSLOP**:

- their files are copied in, and files that changed are put back;
- anything else in the folder (a mod someone dropped in by hand) is moved to SLAPorSLOP's quarantine
  folder, and the player is told that mods must be published on SLAPorSLOP;
- in **sandbox mode** the folder is read-only, so the game can't put anything there itself.

Your game loads whatever is in the folder, its usual way. Don't download into it or anywhere
else.

**2. `SLOP_MODS`.** When it starts your game, the SLAPorSLOP app sets `SLOP_MODS`: the folders of the
mods the player added, separated like `PATH` (`;` on Windows, `:` elsewhere), each holding one
mod's files exactly as SLAPorSLOP checked them. If it isn't set, no mods were added.

```gdscript
# Godot
var mods := OS.get_environment("SLOP_MODS")
var sep := ";" if OS.get_name() == "Windows" else ":"
for dir in mods.split(sep, false):
    for file in DirAccess.get_files_at(dir):
        if file.ends_with(".pck"):
            ProjectSettings.load_resource_pack(dir.path_join(file))
```

Either way:

- Load mods only from there. Never load mods, packs or scripts a server or another player sent,
  or anything downloaded outside SLAPorSLOP.
- **Your game loads its mods itself.** Injectors that patch the game from outside (BepInEx,
  MelonLoader, Doorstop) aren't allowed.
- Read mod data as carefully as anything else (rules 3 to 5 below).
- Tell modders in your README which files and layout your game reads.

**Engines.** Godot has no mod system of its own: load `.pck` packs from the mods folder with
`ProjectSettings.load_resource_pack`, or use a mod loader that reads `mods/` next to the game
(name it as a folder in the game's files). Unity: load assemblies or asset bundles from the
mods folder. Unreal: name `Content/Paks/~mods` (or your game's paks folder), all files straight
in the folder.

### Getting a server's mods

When a server or lobby needs mods, your game asks the SLAPorSLOP app for them by SLAPorSLOP address (and
version, if you like). The SLAPorSLOP app shows the player the list, with what each mod is, whether it
contains code and whether it goes online, and the player says yes or no. On yes, it downloads
each from SLAPorSLOP, checks it against SLAPorSLOP's signature, adds it to your game, and tells your game.
Only approved mods for your game can be added; the player sees any that aren't.

When it starts your game, the SLAPorSLOP app sets **`SLOP_LINK`**: a folder for this run of your game,
with `requests/` and `answers/` in it. It works the same in sandbox mode and offline.

1. Write the request as `requests/<name>.json`. Write `<name>.tmp` first, then rename it, so SLAPorSLOP
   never reads half a file. `<name>` is letters, digits, `-` and `_`:
   `{"mods": [{"slug": "dragons", "version": "1.2.0"}], "for": "Castle Rock server"}`. `for` is
   shown to the player.
2. Every second or two, read `answers/<name>.json`. It says `{"status": "waiting"}` until the
   player answers, then:
   - `done`: `mods` says for each `added`, `already_added`, `version_differs` (another version
     was added) or `unavailable`, and `folders` lists all its mod folders now, as in
     `SLOP_MODS`. With your own mods folder, they're already in it.
   - `declined`: the player said no.
   - `failed`: `message` says why (a bad request, or one already waiting for the player).

Then load the new mods (or ask the player to restart). Servers should list mods by SLAPorSLOP address
and version so every player has the same files. If `SLOP_LINK` isn't set, the game wasn't started
from SLAPorSLOP: tell the player which mods to add in their SLAPorSLOP library.

```gdscript
# Godot: ask for a server's mods, then wait for the player
var link := OS.get_environment("SLOP_LINK")   # empty when not started from SLAPorSLOP

func request_mods(names: Array, server: String) -> void:
    var name := "r%d" % Time.get_ticks_msec()
    var tmp := link.path_join("requests/%s.tmp" % name)
    var f := FileAccess.open(tmp, FileAccess.WRITE)
    f.store_string(JSON.stringify({"mods": names.map(func(n): return {"slug": n}), "for": server}))
    f.close()
    DirAccess.rename_absolute(tmp, link.path_join("requests/%s.json" % name))
    var answer_path := link.path_join("answers/%s.json" % name)
    while true:
        await get_tree().create_timer(1.0).timeout
        if not FileAccess.file_exists(answer_path):
            continue
        var answer = JSON.parse_string(FileAccess.get_file_as_string(answer_path))
        if answer and answer["status"] != "waiting":
            mods_answered(answer)   # your code: load the new mods, or say they were declined
            return
```

### Publishing a mod

Anyone can publish a mod for any app on SLAPorSLOP: on the app's page, under **Community**, choose
**Publish a mod**. A mod lives in your own repository, and each release is **one `.zip` of the
mod's files for every platform**, with no program to start (platform `any` when submitting by
hand). SLAPorSLOP checks it like an app; you publish each release, and put the mod in the store
(the Community area of the app's page) from its Overview. Players add it to the installed game in the SLAPorSLOP app, which hands it to the game when it
starts (see [Loading mods in your game](#loading-mods-in-your-game)). Say in your mod's
description which version of the game it's for.

A mod **may contain code**. Then the source check marks it **mod with code**, and players see
that. A mod with networking code is marked **goes online**: that's allowed, but players see it, and sandbox mode is suggested for the game it's added to. Say in
your description what the code does and what it connects to. A mod may only add to its game:
no program to start, no code from a server, no updating itself, no loading other mods. Browser
games can't have mods yet.

### Publishing a community build

A community build (a modded version, port, fix or translation) is built from **your own fork**
of an app on SLAPorSLOP: on the app's page, under **Community**, choose **Register a branch from your
fork**. It's held to the same rules as a new app. The form asks what creating an app asks: its
licence, platforms, age rating and content labels, what it connects to online, and whether it
works in sandbox mode. Every release is scanned and its source checked, and you publish it.
It starts from the original's answers. It **can't be rated below the original** and keeps the
original's content labels; add to them if your build adds stronger content.

Players install it beside the original and can pick it from the list on the original's
**Play** button. It's an app of its own, so it gets **its own save folder** (`SLOP_SAVE_DIR`
names it). Keep the original's save format if you can: players are offered to copy their saves
across when they pick your build.

Browser games can't have community builds yet, and a community build can't play in the browser.

### Rules for the code

1. **Never run code from the network or from downloaded files.** (Mods from SLAPorSLOP are the
   exception: see [Loading mods in your game](#loading-mods-in-your-game).) No `eval`, `exec`,
   `loadstring`, `new Function`, `Assembly.Load` on downloaded bytes, Java class loaders,
   `dlopen`/`LoadLibrary` on downloaded files, Godot `load_resource_pack` or setting
   `GDScript.source_code`, or Unity `AssetBundle` loads from a server.
2. **Never update yourself.** No Electron `autoUpdater`, Squirrel, Velopack, NetSparkle,
   `self_update` or similar. SLAPorSLOP delivers updates.
3. **Use data formats that can't rebuild objects.** For anything from a server, another player,
   or a file a player could have been sent (saves, levels), use JSON, MessagePack, protobuf,
   FlatBuffers or your own plain format. Never use .NET `BinaryFormatter` (or `SoapFormatter`,
   `NetDataContractSerializer`, Json.NET with `TypeNameHandling` other than `None`), Python
   `pickle`/`marshal`/`yaml.load` (use `yaml.safe_load`), Java `ObjectInputStream`, Godot
   `bytes_to_var_with_objects`, `get_var(true)` or `str_to_var`, or Lua `loadstring` as a
   deserializer.
4. **Treat every message as hostile.** Check sizes and counts before allocating, check every
   index and enum, and drop messages that don't parse. Don't trust a client's claims: the server
   decides what happens in the game (where players are, what they hit, what they own).
5. **Keep downloaded content in its place.** Write only inside the game's own data folder.
   Reject archive entries with `..`, absolute paths or links. Never use a name from the network
   as a file path without checking it.
6. **Never start programs from what a server says.** No shell commands or opening URLs a server
   sends without the player seeing and confirming the address.
7. **Encrypt connections** to your own servers (TLS or the engine's encrypted transport), so
   nobody between the player and the server can change what's sent.
8. **Say what your app connects to.** Under **Online** on your store page, tick what it connects
   to (your servers or database, servers players host, direct connections between players,
   other online services) and name your servers. Slop Pulse doesn't count.

Rules 1 and 2 are the Content Policy's rule on code from outside SLAPorSLOP. It doesn't cover
browser games or dedicated servers (see [Dedicated servers](#dedicated-servers)).

### What SLAPorSLOP does

- The **source check** reads your code at each release's commit and notes the patterns above
  (code loading, self-updaters, unsafe data formats). Each is shown to you before you publish, and
  logged; `get_fixes` lists them.
- Anyone can report an app that **runs code from outside SLAPorSLOP**; reports are reviewed within
  24 hours. That reason isn't offered, or taken, for browser games or dedicated servers, which the
  rule doesn't cover.
- The source check also notes **networking code**. If your code goes online but your store
  page doesn't say so, that's a note for you to fix on the store page.
- Store pages of apps that go online tell players that SLAPorSLOP can't check the servers, and
  suggest running the app in **sandbox mode** in the SLAPorSLOP app; see
  [Saves and sandbox mode](#saves-and-sandbox-mode).

### Dedicated servers

A **dedicated server** is a program people run on their own computer, or on a host they rent, so
others can play a game together. SLAPorSLOP only hands out the program: players host servers
themselves, and SLAPorSLOP doesn't run them, list the ones running or match players to them.

Add it to your game: on the game's **Store page** tab, under **Dedicated server (optional)**,
choose **Add a dedicated server** and give its repository (an AI agent uses
`add_dedicated_server`). It lives in **its own repository**, never the game's: split a repository
that holds both first. It's an app of its own: a download for Windows and/or Linux, with its own
releases, built and checked like any other app (Slop Build works as usual) and published by you.
Put it in the store from its Overview once a release is published (a private game's servers
go public with the game). A game can have several (a world server and a
lobby server, say), each from its own repository.

It has **no store page of its own**. It's shown on the game's page, in a **Dedicated server**
section with **Get the server** and, on the website, the file to download with its SHA-256 for
hosts without the SLAPorSLOP app. Its own address opens the game's page, it's never listed in
search or the categories on its own, and the **Servers** category lists your game. Players who
get the game get the client only, unless they tick **Also get the dedicated server**. It's in the
store only while the game is: delisting or freezing the game takes its servers out with it. A
private game's server is shared with the same people, and goes public with the game.

Its versions are its own, like any app's: SLAPorSLOP doesn't check which server versions work
with which game versions. Running it isn't playtime, and it has no votes, reviews or donations of
its own (they're the game's). Its age rating is at least the game's.

Not for servers only you run: for those, choose **Connects to the maker's servers or database**
under the game's Online answers instead. A server-like program with no game on SLAPorSLOP is a
tool: publish it as an ordinary app.

It has to really be a dedicated server: a server or headless program people run so others can
play your game. Anything else added as a server (a playable game, a launcher, a tool) is held to
the rules for an ordinary download, rules 1 and 2 included, and SLAPorSLOP staff take it out of the
store as misleading.
Servers published on their own before servers could be added to games keep the tag
**Dedicated Server** and stay in the Servers category until you add them to your game; nothing
else changes for them.

What's different for a server:

- It may download and run **mods, maps and plugins from other places**, such as a mod site or
  its own plugin list. The Content Policy's rule on code from outside SLAPorSLOP doesn't cover
  dedicated servers, so rules 1 and 2 above aren't asked of it, and SLAPorSLOP staff don't act
  on a server for loading code that way.
- SLAPorSLOP checks only what's in the release, and says so. When the source check finds code
  loading, the server's store page says **Loads code from outside SLAPorSLOP**: "Dedicated
  servers may load mods, maps and plugins from other places." Its fix is a suggestion, not a
  must. Say in the description what the server loads, and from where.
- Everything else applies: it's built from its source and checked like every other release,
  and every other Content Policy rule covers it. Rules 3 to 8 protect whoever runs the server and
  everyone who connects to it: follow them. For a server, an unsafe data format (rule 3) is a
  suggestion in your fix list: replace it, but it doesn't stop the server on its own.

## Saves and sandbox mode

Players can run any app in **sandbox mode** in the SLAPorSLOP app: the app can use only its own
files, mods and **save folder**, plus the screen, sound, graphics card and controllers. SLAPorSLOP
suggests it for apps that go online. So players can switch between sandbox and normal mode
without losing anything, **local saves must live in SLAPorSLOP's save folder**.

None of this applies to a [browser game](#browser-games): it runs in the player's browser, not
in the SLAPorSLOP app.

When the SLAPorSLOP app starts your app, it sets **`SLOP_SAVE_DIR`**: a folder that belongs to your
app, the same in both modes, outside the installed files (updates never touch it), and kept when
the player uninstalls.

**Where it is.** Each app has its own, named after its store address:

| | The save folder for `your-app` |
|---|---|
| Linux | `~/.local/share/dev.ironpoint.slop/library/saves/your-app/` |
| Windows | `%APPDATA%\dev.ironpoint.slop\library\saves\your-app\` |

(On Linux, `~/.local/share` is `$XDG_DATA_HOME` when that's set.) Don't write these paths into
your code: **read `SLOP_SAVE_DIR`**, which is always right. Organise the folder however you like
(`slot1.json`, `settings.cfg`, `logs/`…). A community build of your app has its own address, so
it gets its own folder.

1. **If your app keeps anything on the player's computer** (saves, settings, logs,
   screenshots), and `SLOP_SAVE_DIR` is set, keep it there and nowhere else. When it isn't set,
   your app is running outside SLAPorSLOP: use your usual place.
2. **Saves on your own server are fine,** and often better. This rule only covers what's
   written on the player's computer.
3. **Saves are data, never code.** Plain formats only (JSON, MessagePack, your own format), read
   carefully, as in rules 3 and 5 under [Rules for the code](#rules-for-the-code). Never put
   programs, libraries, scripts or packs in the save folder. SLAPorSLOP moves programs and libraries
   out of it before every start, and takes execute permission off its files.
4. Don't write anywhere else: not the home folder, Documents, the desktop, or `%APPDATA%` by
   name. In sandbox mode those don't exist, and the app will fail or lose its saves.
5. Keep caches out of the save folder. On Linux, `XDG_CACHE_HOME` points to a separate cache
   folder; elsewhere, a `cache` subfolder you're happy to lose is fine.

**Engines that need no change:** the SLAPorSLOP app points the usual per-user folders inside the save
folder, so Godot's `user://` works as it is on Linux and Windows, and so do most engines on Linux
(they follow `XDG_DATA_HOME` and `XDG_CONFIG_HOME`). **Unity on Windows, .NET's
`Environment.SpecialFolder`, Electron's `app.getPath` and anything that asks Windows for a
known folder don't follow it:** read `SLOP_SAVE_DIR` instead.

```csharp
// Unity / .NET
var dir = Environment.GetEnvironmentVariable("SLOP_SAVE_DIR");
var saves = string.IsNullOrEmpty(dir) ? Application.persistentDataPath : dir;
```

```js
// Electron: before the app is ready
if (process.env.SLOP_SAVE_DIR) app.setPath("userData", process.env.SLOP_SAVE_DIR);
```

```python
saves = os.environ.get("SLOP_SAVE_DIR") or platformdirs.user_data_dir("my-game")
```

Also in sandbox mode: no other programs' files, and the network unless the player blocked it
(offered only when your store page says the app doesn't go online). On Linux there's no session
bus (no system tray, notifications or keyring). On Windows the app runs in an **AppContainer**,
the sandbox Store apps use: Windows' known folders (`FOLDERID_RoamingAppData` and the like) point
into the container, not the save folder, so read `SLOP_SAVE_DIR`; temporary files (`TEMP`) go
to a cache folder; and it can't log the player off or switch desktops. If your app follows the rules above, tick **Works in sandbox mode**
on its store page.

**What SLAPorSLOP checks.** Every release's source check says where it saves, on your Releases page
and to SLAPorSLOP staff:

| The check shows | Means |
|---|---|
| Saves in SLAPorSLOP's save folder | The code reads `SLOP_SAVE_DIR`, or uses Godot's `user://` |
| No local saves found | Neither, and no writes to the player's folders: fine if it saves nothing locally or only on your server |
| Saves outside SLAPorSLOP's save folder | It writes to fixed per-user folders (Documents, `%APPDATA%`, the home folder, Unity's `persistentDataPath`, Electron's `userData`…), listed with file and line |

Saving outside the folder is a note asking you to move them, not a rejection. But while your
newest release does, players aren't told your app works in sandbox mode, even if you ticked it,
and your fix list asks you to fix it or untick it.

## SLAPorSLOP in your code

Ready-made code for the three things a game does with SLAPorSLOP besides Pulse: **saves** in
`SLOP_SAVE_DIR`, **mods** from your own mods folder and `SLOP_MODS`, and **asking for a server's
mods** through `SLOP_LINK`. Each works unchanged outside the SLAPorSLOP app (your own save folder, no
mods, `no_link`). SLAPorSLOP's tests run every one of them against the real SLAPorSLOP app code, so copy
them as they are. For Godot, use the GDScript in [Loading mods in your game](#loading-mods-in-your-game)
and [Getting a server's mods](#getting-a-servers-mods).

| Language | Saves | Mods | Server's mods |
|---|---|---|---|
| Python | `save_json`, `load_json` | `mod_dirs` | `request_mods` |
| Rust (with `serde_json`) | `save`, `load` | `mod_dirs` | `request_mods` (blocks: use a thread) |
| C# (Unity, .NET, Godot C#) | `Slop.Save`, `Slop.Load` | `Slop.ModDirs` | `await Slop.RequestMods` |
| C++17 (Unreal, your own engine) | `slop::save`, `slop::load` | `slop::mod_dirs` | `slop::request_mods` (blocks: use a thread) |

Pass your usual save folder as the fallback (in Unity, `Application.persistentDataPath`; in
Unreal, `FPaths::ProjectSavedDir()`), and your mods folder's path if you named one on your
store page.

**Python** (`slop.py`)

```python
# SLAPorSLOP for Python games: saves, mods and asking the SLAPorSLOP app for a server's mods.
# Standard library only. Outside the SLAPorSLOP app it falls back: your own save folder, no mods,
# and request_mods answers "no_link".
import json, os, time

def save_dir(fallback):
    """Where saves, settings and logs go: SLAPorSLOP's save folder, else `fallback`."""
    path = os.environ.get("SLOP_SAVE_DIR") or fallback
    os.makedirs(path, exist_ok=True)
    return path

def save_json(fallback, name, data):
    """Saves safely: a new file first, renamed over the old one."""
    path = os.path.join(save_dir(fallback), name)
    with open(path + ".tmp", "w", encoding="utf-8") as f:
        json.dump(data, f)
    os.replace(path + ".tmp", path)

def load_json(fallback, name):
    """A save, or {} when it's missing, too big or not a JSON object."""
    path = os.path.join(save_dir(fallback), name)
    try:
        if os.path.getsize(path) > 1024 * 1024:
            return {}
        with open(path, encoding="utf-8") as f:
            data = json.load(f)
        return data if isinstance(data, dict) else {}
    except (OSError, ValueError):
        return {}

def mod_dirs(own_folder=None):
    """Every mod folder: your game's own mods folder (if you named one on your store page),
    then SLOP_MODS. Each holds one mod from SLAPorSLOP."""
    found, seen = [], set()
    if own_folder and os.path.isdir(own_folder):
        for name in sorted(os.listdir(own_folder)):
            if os.path.isdir(os.path.join(own_folder, name)):
                found.append(os.path.join(own_folder, name))
                seen.add(name)
    for d in filter(None, os.environ.get("SLOP_MODS", "").split(os.pathsep)):
        address = os.path.basename(os.path.dirname(d)) if os.path.basename(d) == "files" else os.path.basename(d)
        if address not in seen:
            seen.add(address)
            found.append(d)
    return found

def request_mods(mods, for_whom, give_up_after=600):
    """Asks the SLAPorSLOP app for mods by address, e.g. [{"slug": "dragons", "version": "1.2.0"}].
    The player confirms. Returns the answer: "done" (with "mods" and "folders"), "declined",
    "failed" (with "message"), "no_link" or "timeout"."""
    link = os.environ.get("SLOP_LINK")
    if not link:
        return {"status": "no_link"}
    name = "r%d" % time.time_ns()
    tmp = os.path.join(link, "requests", name + ".tmp")
    with open(tmp, "w", encoding="utf-8") as f:
        json.dump({"mods": mods, "for": for_whom}, f)
    os.replace(tmp, os.path.join(link, "requests", name + ".json"))
    answer_path = os.path.join(link, "answers", name + ".json")
    until = time.monotonic() + give_up_after
    while time.monotonic() < until:
        time.sleep(0.5)
        try:
            with open(answer_path, encoding="utf-8") as f:
                answer = json.load(f)
        except (OSError, ValueError):
            continue
        if answer.get("status") != "waiting":
            return answer
    return {"status": "timeout"}
```

**Rust** (`slop.rs`)

```rust
//! SLAPorSLOP for Rust games: saves, mods and asking the SLAPorSLOP app for a server's mods. Needs
//! `serde_json`. Outside the SLAPorSLOP app it falls back: your own save folder, no mods, and
//! `request_mods` answers "no_link".
use std::{
    env, fs, io,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// Where saves, settings and logs go: SLAPorSLOP's save folder, else `fallback`.
pub fn save_dir(fallback: &Path) -> PathBuf {
    env::var_os("SLOP_SAVE_DIR")
        .filter(|d| !d.is_empty())
        .map_or_else(|| fallback.to_path_buf(), PathBuf::from)
}

/// Saves safely: a new file first, renamed over the old one.
pub fn save(fallback: &Path, name: &str, data: &[u8]) -> io::Result<()> {
    let dir = save_dir(fallback);
    fs::create_dir_all(&dir)?;
    let tmp = dir.join(format!("{name}.tmp"));
    fs::write(&tmp, data)?;
    fs::rename(&tmp, dir.join(name))
}

/// A save, or `None` when it's missing or over 1 MiB.
pub fn load(fallback: &Path, name: &str) -> Option<Vec<u8>> {
    let path = save_dir(fallback).join(name);
    (fs::metadata(&path).ok()?.len() <= 1024 * 1024).then(|| fs::read(&path).ok())?
}

/// Every mod folder: your game's own mods folder (if you named one on your store page), then
/// `SLOP_MODS`. Each holds one mod from SLAPorSLOP.
pub fn mod_dirs(own_folder: Option<&Path>) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = Vec::new();
    if let Some(own) = own_folder {
        let mut subs: Vec<PathBuf> = fs::read_dir(own)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        subs.sort();
        found.extend(subs);
    }
    let address = |p: &Path| -> Option<String> {
        let p = if p.file_name()? == "files" { p.parent()? } else { p };
        Some(p.file_name()?.to_string_lossy().into_owned())
    };
    for dir in env::split_paths(&env::var_os("SLOP_MODS").unwrap_or_default()) {
        if !dir.as_os_str().is_empty() && !found.iter().any(|f| address(f) == address(&dir)) {
            found.push(dir);
        }
    }
    found
}

/// Asks the SLAPorSLOP app for mods by address, e.g. `json!([{"slug": "dragons", "version": "1.2.0"}])`.
/// The player confirms. Returns the answer: "done" (with "mods" and "folders"), "declined",
/// "failed" (with "message"), "no_link" or "timeout". Blocks: call it off your main loop.
pub fn request_mods(mods: serde_json::Value, for_whom: &str, give_up_after: Duration) -> serde_json::Value {
    let Some(link) = env::var_os("SLOP_LINK").filter(|l| !l.is_empty()).map(PathBuf::from) else {
        return serde_json::json!({ "status": "no_link" });
    };
    let name = format!("r{}", now_ns());
    let tmp = link.join("requests").join(format!("{name}.tmp"));
    let body = serde_json::json!({ "mods": mods, "for": for_whom });
    if fs::write(&tmp, body.to_string())
        .and_then(|_| fs::rename(&tmp, link.join("requests").join(format!("{name}.json"))))
        .is_err()
    {
        return serde_json::json!({ "status": "failed", "message": "couldn't write the request" });
    }
    let answer_path = link.join("answers").join(format!("{name}.json"));
    let until = Instant::now() + give_up_after;
    while Instant::now() < until {
        std::thread::sleep(Duration::from_millis(500));
        let answer = fs::read(&answer_path)
            .ok()
            .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok());
        if let Some(answer) = answer.filter(|a| a["status"] != "waiting") {
            return answer;
        }
    }
    serde_json::json!({ "status": "timeout" })
}

fn now_ns() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos())
}
```

**C#** (`Slop.cs`)

```csharp
// SLAPorSLOP for C# games (Unity, .NET, Godot C#): saves, mods and asking the SLAPorSLOP app for a server's
// mods. No packages needed. Outside the SLAPorSLOP app it falls back: your own save folder, no mods,
// and RequestMods answers "no_link".
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading.Tasks;

public static class Slop
{
    /// Where saves, settings and logs go: SLAPorSLOP's save folder, else `fallback`
    /// (in Unity, Application.persistentDataPath).
    public static string SaveDir(string fallback)
    {
        var dir = Environment.GetEnvironmentVariable("SLOP_SAVE_DIR");
        dir = string.IsNullOrEmpty(dir) ? fallback : dir;
        Directory.CreateDirectory(dir);
        return dir;
    }

    /// Saves safely: a new file first, then swapped in for the old one.
    public static void Save(string fallback, string name, string text)
    {
        var path = Path.Combine(SaveDir(fallback), name);
        File.WriteAllText(path + ".tmp", text);
        if (File.Exists(path)) File.Replace(path + ".tmp", path, null);
        else File.Move(path + ".tmp", path);
    }

    /// A save, or null when it's missing or over 1 MiB.
    public static string Load(string fallback, string name)
    {
        var file = new FileInfo(Path.Combine(SaveDir(fallback), name));
        return file.Exists && file.Length <= 1024 * 1024 ? File.ReadAllText(file.FullName) : null;
    }

    /// Every mod folder: your game's own mods folder (if you named one on your store page), then
    /// SLOP_MODS. Each holds one mod from SLAPorSLOP.
    public static List<string> ModDirs(string ownFolder = null)
    {
        var found = new List<string>();
        if (ownFolder != null && Directory.Exists(ownFolder))
            found.AddRange(Directory.GetDirectories(ownFolder).OrderBy(d => d, StringComparer.Ordinal));
        string Address(string d) =>
            Path.GetFileName(d) == "files" ? Path.GetFileName(Path.GetDirectoryName(d)) : Path.GetFileName(d);
        var list = Environment.GetEnvironmentVariable("SLOP_MODS") ?? "";
        foreach (var dir in list.Split(new[] { Path.PathSeparator }, StringSplitOptions.RemoveEmptyEntries))
            if (!found.Any(f => Address(f) == Address(dir))) found.Add(dir);
        return found;
    }

    /// Asks the SLAPorSLOP app for mods by address (and version, or null). The player confirms.
    /// Returns the answer's JSON; its "status" is "done", "declined", "failed", "no_link" or
    /// "timeout" (see Status). Await it; it doesn't block your game.
    public static async Task<string> RequestMods(IEnumerable<(string slug, string version)> mods, string forWhom,
        double giveUpAfterSeconds = 600)
    {
        var link = Environment.GetEnvironmentVariable("SLOP_LINK");
        if (string.IsNullOrEmpty(link)) return "{\"status\":\"no_link\"}";
        var name = "r" + DateTime.UtcNow.Ticks;
        var body = new StringBuilder("{\"mods\":[");
        body.Append(string.Join(",", mods.Select(m =>
            m.version == null ? $"{{\"slug\":{Quote(m.slug)}}}" : $"{{\"slug\":{Quote(m.slug)},\"version\":{Quote(m.version)}}}")));
        body.Append("],\"for\":").Append(Quote(forWhom)).Append('}');
        var tmp = Path.Combine(link, "requests", name + ".tmp");
        File.WriteAllText(tmp, body.ToString());
        File.Move(tmp, Path.Combine(link, "requests", name + ".json"));
        var answerPath = Path.Combine(link, "answers", name + ".json");
        var until = DateTime.UtcNow.AddSeconds(giveUpAfterSeconds);
        while (DateTime.UtcNow < until)
        {
            await Task.Delay(500);
            string answer;
            try { answer = File.ReadAllText(answerPath); } catch (IOException) { continue; }
            var status = Status(answer);
            if (status != null && status != "waiting") return answer;
        }
        return "{\"status\":\"timeout\"}";
    }

    /// An answer's "status". (Parse the rest with your JSON library: JsonUtility, System.Text.Json…)
    public static string Status(string answerJson)
    {
        var m = Regex.Match(answerJson ?? "", "\"status\"\\s*:\\s*\"([a-z_]+)\"");
        return m.Success ? m.Groups[1].Value : null;
    }

    static string Quote(string s)
    {
        var sb = new StringBuilder("\"");
        foreach (var c in s)
        {
            if (c == '"' || c == '\\') sb.Append('\\').Append(c);
            else if (c < ' ') sb.Append("\\u").Append(((int)c).ToString("x4"));
            else sb.Append(c);
        }
        return sb.Append('"').ToString();
    }
}
```

**C++17** (`slop.hpp`): in Unreal, standard C++ works in game code as it is.

```cpp
// SLAPorSLOP for C++ games (Unreal, or your own engine): saves, mods and asking the SLAPorSLOP app for a
// server's mods. C++17, standard library only. Outside the SLAPorSLOP app it falls back: your own
// save folder, no mods, and request_mods answers "no_link".
#pragma once
#include <algorithm>
#include <chrono>
#include <cstdio>
#include <cstdlib>
#include <filesystem>
#include <fstream>
#include <optional>
#include <sstream>
#include <string>
#include <thread>
#include <utility>
#include <vector>

namespace slop {
namespace fs = std::filesystem;

inline std::string env(const char* name) {
    const char* v = std::getenv(name);
    return v ? v : "";
}

// Where saves, settings and logs go: SLAPorSLOP's save folder, else `fallback`.
inline fs::path save_dir(const fs::path& fallback) {
    std::string dir = env("SLOP_SAVE_DIR");
    fs::path path = dir.empty() ? fallback : fs::u8path(dir);
    fs::create_directories(path);
    return path;
}

// Saves safely: a new file first, renamed over the old one.
inline bool save(const fs::path& fallback, const std::string& name, const std::string& data) {
    fs::path path = save_dir(fallback) / name, tmp = path;
    tmp += ".tmp";
    {
        std::ofstream out(tmp, std::ios::binary);
        if (!(out << data)) return false;
    }
    std::error_code ec;
    fs::rename(tmp, path, ec);
    return !ec;
}

// A save, or nothing when it's missing or over 1 MiB.
inline std::optional<std::string> load(const fs::path& fallback, const std::string& name) {
    fs::path path = save_dir(fallback) / name;
    std::error_code ec;
    auto size = fs::file_size(path, ec);
    if (ec || size > 1024 * 1024) return std::nullopt;
    std::ifstream in(path, std::ios::binary);
    std::stringstream buf;
    buf << in.rdbuf();
    return buf.str();
}

// Every mod folder: your game's own mods folder (if you named one on your store page), then
// SLOP_MODS. Each holds one mod from SLAPorSLOP.
inline std::vector<fs::path> mod_dirs(const fs::path& own_folder = {}) {
    std::vector<fs::path> found;
    std::error_code ec;
    if (!own_folder.empty() && fs::is_directory(own_folder, ec)) {
        for (auto& e : fs::directory_iterator(own_folder, ec))
            if (e.is_directory()) found.push_back(e.path());
        std::sort(found.begin(), found.end());
    }
    auto address = [](const fs::path& p) {
        return p.filename() == "files" ? p.parent_path().filename() : p.filename();
    };
#ifdef _WIN32
    const char sep = ';';
#else
    const char sep = ':';
#endif
    std::stringstream list(env("SLOP_MODS"));
    for (std::string item; std::getline(list, item, sep);) {
        if (item.empty()) continue;
        fs::path dir = fs::u8path(item);
        bool known = false;
        for (auto& f : found) known = known || address(f) == address(dir);
        if (!known) found.push_back(dir);
    }
    return found;
}

inline std::string quote(const std::string& s) {
    std::string out = "\"";
    for (char c : s) {
        if (c == '"' || c == '\\') { out += '\\'; out += c; }
        else if (static_cast<unsigned char>(c) < 0x20) { char b[8]; std::snprintf(b, sizeof b, "\\u%04x", c); out += b; }
        else out += c;
    }
    return out + "\"";
}

// An answer's "status": done, declined, failed, waiting, no_link or timeout.
inline std::string status(const std::string& answer) {
    auto at = answer.find("\"status\"");
    if (at == std::string::npos) return "";
    auto start = answer.find('"', answer.find(':', at) + 1);
    auto end = answer.find('"', start + 1);
    return start == std::string::npos || end == std::string::npos ? "" : answer.substr(start + 1, end - start - 1);
}

// Asks the SLAPorSLOP app for mods by address and version ("" for any). The player confirms. Returns
// the answer's JSON (see status()). Blocks: call it on a worker thread.
inline std::string request_mods(const std::vector<std::pair<std::string, std::string>>& mods,
                                const std::string& for_whom, std::chrono::seconds give_up_after = std::chrono::seconds(600)) {
    std::string link = env("SLOP_LINK");
    if (link.empty()) return "{\"status\":\"no_link\"}";
    fs::path dir = fs::u8path(link);
    std::string name = "r" + std::to_string(std::chrono::steady_clock::now().time_since_epoch().count());
    std::string body = "{\"mods\":[";
    for (size_t i = 0; i < mods.size(); ++i) {
        body += (i ? "," : "") + std::string("{\"slug\":") + quote(mods[i].first);
        if (!mods[i].second.empty()) body += ",\"version\":" + quote(mods[i].second);
        body += "}";
    }
    body += "],\"for\":" + quote(for_whom) + "}";
    fs::path tmp = dir / "requests" / (name + ".tmp");
    { std::ofstream out(tmp, std::ios::binary); out << body; }
    std::error_code ec;
    fs::rename(tmp, dir / "requests" / (name + ".json"), ec);
    if (ec) return "{\"status\":\"failed\",\"message\":\"couldn't write the request\"}";
    fs::path answer_path = dir / "answers" / (name + ".json");
    auto until = std::chrono::steady_clock::now() + give_up_after;
    while (std::chrono::steady_clock::now() < until) {
        std::this_thread::sleep_for(std::chrono::milliseconds(500));
        std::ifstream in(answer_path, std::ios::binary);
        if (!in) continue;
        std::stringstream buf;
        buf << in.rdbuf();
        std::string s = status(buf.str());
        if (!s.empty() && s != "waiting") return buf.str();
    }
    return "{\"status\":\"timeout\"}";
}

}  // namespace slop
```

## Browser demos for new games

For a new game's first 14 days on SLAPorSLOP, players can try it in their browser from its store page,
with nothing to install. Export a web build (Godot: the Web export; any engine whose build runs in
a browser), zip it with `index.html` at the top, attach it to a release on your repository, and
paste its address under **Browser demo** on the Settings tab. SLAPorSLOP scans it and hosts it from a
separate address until the 14 days are up, then deletes it.

- Up to 100 MB zipped (250 MB unpacked).
- Demos can't go online: they reach only their own files. Show the part of the game that works
  offline.
- There are a limited number of demo slots, and a daily traffic limit; when it's reached,
  players are asked to install the game instead.

A demo isn't a [browser game](#browser-games). A demo is a scanned web build of a game players
download, hosted by SLAPorSLOP for 14 days. A browser game plays on your own site for as long as
it's on SLAPorSLOP, and has no demo: it already plays in the browser.

## Hand the person one link

Without a connection to SLAPorSLOP (or before the person has an account), you can still fill in
the **New app** form for them and give them one link to open. They sign in if needed (a new
account works too), see the form filled in, check it, and press **Create draft** themselves.
Nothing is sent until they do.

Build the link: `/publish/new#fill=` on this site, followed by
`encodeURIComponent(JSON.stringify(fields))`. The fields go after `#`, so they never reach
SLAPorSLOP's server. Leave out anything you don't know. Fields that are wrong or unknown are left
out, and the form tells the person which ones and why.

| Field | Type | Rules |
|---|---|---|
| `title` | string | 1–80 characters, one line |
| `slug` | string | the store address: 3–60 lowercase letters, numbers and single dashes (check it with `/v1/check/store-address`). Leave it out and it follows the title. |
| `summary` | string | 1–200 characters, one line |
| `description_md` | string | up to 20,000 characters, Markdown (no HTML or images) |
| `visibility` | `"public"` or `"private"` | |
| `kind` | `"game"` or `"app"` | |
| `stage` | `"coming_soon"`, `"beta"` or `"released"` | |
| `repo_url` | string | the repository's `https://` address, up to 300 characters, no `?query` or `#fragment` |
| `license_spdx` | string | an SPDX ID such as `MIT` or `GPL-3.0-only`, up to 64 characters |
| `min_age` | number | 0, 3, 7, 12, 16 or 18 |
| `content_labels` | list | `romance`, `suggestive`, `violence`, `horror`, `strong_language`, `gambling_themes` |
| `platforms` | list | `windows`, `linux`, `linux-deb`, `linux-rpm` (Linux needs `linux-deb` and/or `linux-rpm` too), or `browser` alone for a [browser game](#browser-games) (`kind` `game`, `visibility` `public`) |
| `play_address` | string | a browser game's `https://` address, up to 2,000 characters; only with `platforms` `["browser"]`. It's sent as the first release when the person presses Create |
| `tags` | list of tag slugs | up to 10, from `/v1/categories` |
| `online` | list | `own_servers`, `player_servers`, `peer_to_peer`, `other_services` (empty if it never goes online) |
| `online_hosts` | list of strings | up to 10 server names, like `play.example.com` or `play.example.com:7777` |
| `sandbox_ready` | true/false | it keeps saves only in `SLOP_SAVE_DIR` (not for a browser game) |
| `bug_reports` | true/false | take bug reports from players on SLAPorSLOP |
| `accessibility` | list | `remap_controls`, `colorblind`, `subtitles`, `text_size`, `one_handed`, `difficulty`, `no_flashing`, `screen_reader`, `controller` |
| `mods_folder` | object or null | `{"base": "game" or "saves", "path": "mods" (up to 200 characters), "layout": "folder" or "flat"}`; null if it reads `SLOP_MODS` or has no mods (and for a browser game) |

Never put in a link (they're ignored): agreements, repository tokens, or anything about payments.
The person accepts the Publisher Agreement themselves when they press Create. If the repository
is private and outside GitHub, they paste a read-only token themselves.

Example (on slaporslop.games):
`https://slaporslop.games/publish/new#fill=%7B%22title%22%3A%22Harbour%20Lights%22%2C%22slug%22%3A%22harbour-lights%22%2C%22summary%22%3A%22Guide%20the%20boats%20home.%22%2C%22kind%22%3A%22game%22%2C%22stage%22%3A%22beta%22%2C%22repo_url%22%3A%22https%3A%2F%2Fgithub.com%2Fyou%2Fharbour-lights%22%2C%22license_spdx%22%3A%22MIT%22%2C%22min_age%22%3A7%2C%22platforms%22%3A%5B%22windows%22%5D%2C%22tags%22%3A%5B%22puzzle%22%5D%7D`

Tell the person: the form opens filled in. They should check everything, especially the age
rating, content labels, licence and repository, and then press **Create draft** themselves. A
link is used once; make a new one if they need it again.

### A link for hiring someone

The same works for a request to someone on People (an artist, a composer, a writer…).
Write the request with the person, then give them one link to that creative's page: it opens with
the hire form filled in. They sign in if needed, check it, tick the boxes that are theirs and
press **Send request** (or **Ask about it first**) themselves. Nothing is sent until they do.

Build the link: `/people/{handle}#fill=` on this site (the handle is the page's address),
followed by `encodeURIComponent(JSON.stringify(fields))`. A People page is public: read it at
`/v1/people/{handle}` for the skills and packages it offers.

| Field | Type | Rules |
|---|---|---|
| `app_slug` | string | the project the job is for: the store address of one of the person's own apps (a draft counts). Left out, the form starts on their first one |
| `service_id` | string | one of the creative's packages, by its `id`. It brings its skill |
| `skill` | string | one of the skills the creative lists, by its slug (`pixel-art`, `music`…) |
| `request_md` | string | what's needed, exactly: up to 4,000 characters |
| `wanted_by` | string | a date, `YYYY-MM-DD` |

Write `request_md` with care. Once the person accepts an offer, the creative is expected to
deliver exactly what it says, nothing more and nothing less, and any change afterwards is new
work with its own price and date. Put in sizes, quantities, formats, style, references and
deadlines, and ask the person rather than guess.

Never put in a link (they're ignored): that the person has understood this, that they're 18 or
older, whether they're hiring as a business, whether it's a request or a question first, or
anything about agreements and payments. Asking for a quote, accepting an offer and paying are
theirs to do on the site; no agent token can do them.

Example (on slaporslop.games):
`https://slaporslop.games/people/sea-sounds#fill=%7B%22app_slug%22%3A%22harbour-lights%22%2C%22skill%22%3A%22sound%22%2C%22request_md%22%3A%2212%20harbour%20sounds%3A%20waves%20(3)%2C%20gulls%20(3)%2C%20a%20foghorn%2C%20rope%20creaks%20(5).%20WAV%2C%2048%20kHz%2C%2016-bit%2C%20each%20under%2010%20seconds%2C%20the%20waves%20loopable.%22%2C%22wanted_by%22%3A%222030-03-01%22%7D`

Tell the person: the page opens with the request filled in. They should read it word for word,
since it's what the work is measured against, and send it themselves. The link works for that
one page, once. If the creative isn't taking work, the page says so and nothing is kept.

### A link for an open request

People also has a board of open requests, where a maker says what one of their projects needs and
creatives who can be hired put their name forward. Read it at `GET /v1/work-requests` (newest
first, `?skill=` for one skill). A request can be prepared the same way: write it with the
person, then give them one link that opens the request form on People filled in. They sign in if
needed, check it and press **Post request** themselves. Nothing is posted until they do.

Build the link: `/people?view=requests#fill=` on this site, followed by
`encodeURIComponent(JSON.stringify(fields))`.

| Field | Type | Rules |
|---|---|---|
| `app_slug` | string | One of the person's apps whose page is in the store (not a dedicated server) |
| `skill` | string | A skill slug from `GET /v1/people/skills` |
| `title` | string | One line, up to 100 characters. Required for the form to post |
| `description_md` | string | Up to 2,000 characters, simple Markdown. Required for the form to post |
| `wanted_by` | string | `YYYY-MM-DD`, today or later |

Never filled in: the 18-or-older tick, any agreement, and a budget or price (there is none on a
request: the creative sets the price in their quote). A person can have 3 open requests at once,
and each closes by itself after 30 days.

Example (on slaporslop.games):
`https://slaporslop.games/people?view=requests#fill=%7B%22app_slug%22%3A%22my-game%22%2C%22skill%22%3A%22music%22%2C%22title%22%3A%22Main%20theme%22%2C%22description_md%22%3A%22A%2090-second%20loop%20for%20the%20title%20screen.%22%7D`

Tell the person: the link opens the request form filled in for them to check. The request is
public, with their display name and project. Nothing is posted until they press Post request.

## Working with your AI agent

Your own AI coding agent can do most of this for you, from your editor: write and create the
store page, submit releases with notes, read SLAPorSLOP's checks of each release and fix what they find,
put players back on an earlier release while it fixes a broken one, read what players say,
read how many played each day, post your news when you ask it to, register community builds and
mods, offer fixes to the apps you build on, search People for someone to hire, with the
request written out for you to check and send, and read the board of open requests, with a
request of yours written out for you to check and post. Creatives can let it watch People jobs, send
quotes and talk in job conversations, and have their portfolio checked and sent for review after
it changes.

**The easy way: approve it in your browser.** There's no token to copy or keep safe.

1. **Give your AI tool SLAPorSLOP's address**: this site's `/mcp`, e.g.
   `https://slaporslop.games/mcp`. Account → AI agents shows the steps for each tool:
   - Claude Code: `claude mcp add --transport http --scope user slaporslop https://slaporslop.games/mcp`,
     then type `/mcp` in Claude Code (or run `claude mcp login slaporslop`).
   - Claude (web, desktop or phone app): **Customize → Connectors → Add custom connector**, with
     that address as the URL, then **Connect**.
   - Antigravity (`agy` CLI / App / IDE): `agy mcp add slaporslop https://slaporslop.games/mcp`,
     then type `/mcp` in `agy`, select `slaporslop`, and choose **Authenticate** (or in the
     Antigravity App: **Plugins → Installed → MCP Servers → + → + Custom**).
   - ChatGPT: [chatgpt.com/plugins](https://chatgpt.com/plugins) → **+** → **Add custom MCP
     server**, that address, authentication **OAuth**, then **Create as a plugin**.
   - Codex: `codex mcp add slaporslop --url https://slaporslop.games/mcp`, then
     `codex mcp login slaporslop`.
   - Cursor: `{"mcpServers": {"slaporslop": {"url": "https://slaporslop.games/mcp"}}}` in
     `~/.cursor/mcp.json`.
   - Gemini CLI: `gemini mcp add --scope user --transport http slaporslop https://slaporslop.games/mcp`,
     then `/mcp auth slaporslop`.
   - VS Code / GitHub Copilot: Command Palette → **MCP: Add Server** → **HTTP** → paste
     `https://slaporslop.games/mcp`, name it `slaporslop`, save to **Global**.
   - Windsurf: `{"mcpServers": {"slaporslop": {"serverUrl": "https://slaporslop.games/mcp"}}}` in
     `~/.codeium/windsurf/mcp_config.json`, then click **Refresh** in Cascade's MCP panel.
   - OpenCode (Claude, GPT, Gemini, DeepSeek, Kimi, Qwen, local models):
     `opencode mcp add slaporslop --url https://slaporslop.games/mcp --global`, then
     `opencode mcp auth slaporslop`.
   - Grok Build: `grok mcp add --transport http slaporslop https://slaporslop.games/mcp`.
2. **Approve it.** Your tool opens SLAPorSLOP in your browser. Sign in, check which tool is asking
   and where approving sends you, and choose what it can do: look, or also publish; all your apps
   or some; People jobs; how long (a day up to 12 months). Publishing needs the Publisher
   Agreement: the page shows it for you to accept. Only approve a request you just started
   yourself.
3. **Ask it to read `maker_guide` first**, then give it the job: "publish this game on SLAPorSLOP",
   "fix what SLAPorSLOP found in my last release", "offer this fix to the original". Tools that show a
   connection's ready-made requests (in Claude Code, type `/` and look for `slaporslop`) list
   these to pick from: Publish this project, Fix my last release, What's left to do?, What are
   players saying?, Set up my People page, Find someone to hire.

Each tool tells your AI whether it only looks or changes something, so an AI tool that asks before
changes can let it look freely and still check with you before it publishes, rolls back or removes
anything.

It's listed under Account → AI agents, and you can remove it there (or sign it out like a device)
any time. SLAPorSLOP tells you a week and a day before the time you chose is up; after that, your
tool asks you to sign in and approve it again.

**The other way: a token**, for tools that can't sign in to SLAPorSLOP like that.

1. **Account → AI agents → Make token.** Choose what it can do (look, or also publish), which
   apps, whether it handles People jobs, and how long it lasts (a day up to 12 months). A token
   that publishes needs the Publisher Agreement: the page shows it for you to accept when you
   make the token. If it changes later, your agent is told it's waiting, and the page shows it
   again.
2. **Set it up on your computer, never in an AI chat.** The token is a password for your SLAPorSLOP
   account: don't paste it into a chat with Claude, ChatGPT, Codex, Grok or any AI. The page
   walks you through it for Windows, macOS and Linux: save the token once in an environment
   variable, `SLOP_TOKEN`, in your own terminal window (not inside the AI chat, and not with
   Claude Code's `!`), then connect your tool with a reference to that variable, so the token
   itself never appears in a command or setting the AI sees. For example, Claude Code:
   `claude mcp add --transport http --scope user slop <MCP address> --header 'Authorization: Bearer ${SLOP_TOKEN}'`
   (keep the single quotes); Antigravity (`agy`):
   `agy mcp add --type http -H "Authorization: Bearer $SLOP_TOKEN" slop <MCP address>` (on
   Windows PowerShell use `$env:SLOP_TOKEN`); Gemini CLI:
   `gemini mcp add --scope user --transport http slop <MCP address> --header 'Authorization: Bearer ${SLOP_TOKEN}'`;
   Codex: `codex mcp add slop --url <MCP address> --bearer-token-env-var SLOP_TOKEN`;
   OpenCode: `opencode mcp add slop --url <MCP address> --global --header 'Authorization=Bearer {env:SLOP_TOKEN}'`.
   Cursor, VS Code / Copilot, and Windsurf read `${env:SLOP_TOKEN}` in their MCP JSON config;
   other tools (Grok Build, Cline, Roo Code) take the MCP address the page shows with the header
   `Authorization: Bearer <your token>`, set in the tool's MCP or connector settings (or
   SLAPorSLOP's API with the same header).

**When a token runs out:** the page shows how long each token has left. SLAPorSLOP tells you a week
and a day before one expires (and when it has), and so does your agent. **Make a replacement**
on the token fills in the same settings; set the new one up the same way (save it in
`SLOP_TOKEN` again: the commands that connect your tools stay the same), then remove the old
one. If a token ever ends up in a chat, remove it at once and make a new one.

The agent works in your session and your repository; SLAPorSLOP runs no AI for it. It can't pay,
accept agreements or offers, change where money goes, or change your account: those stay with
you. Releases it submits are checked like any other, and only you can publish them. Remove a token any time
(Account → AI agents, or sign it out like a device).

**Fixes:** every problem SLAPorSLOP's checks find comes with exact instructions, on your app's
**To fix** tab ("Copy for your AI"; the tab shows how many must or should be fixed on every one of
your app's pages) and from the agent tool `get_fixes`.

**Before a release:** your agent can run SLAPorSLOP's source check on what you've pushed without
submitting anything (`check_source`). It reads the repository at that commit and lists what a
release there would be sent back for: the licence, purchases, code loaded from outside
SLAPorSLOP, going online without the store page saying so, saves outside `SLOP_SAVE_DIR`. Nothing
is saved. A release still gets the rest: Slop Build's own checks, the scan of the files, and
Defender's check for Windows builds.

## Keeping Windows from blocking your app

Players shouldn't see "Windows protected your PC" or have Defender delete your game. Here's what
SLAPorSLOP does, and the one optional step that helps most.

**What SLAPorSLOP does for you:**

- **No SmartScreen prompt.** Windows' "unrecognized app" prompt appears for files a browser
  downloaded (they're marked as coming from the internet). SLAPorSLOP's app downloads, checks and
  unpacks your files itself, like Steam, so that mark isn't added.
- **Defender checks your build before players get it.** Slop Build (or Slop Check) scans your
  Windows files with Microsoft Defender and today's definitions. If Defender flags them, the
  release goes on hold instead of reaching players and being quarantined there.
- **SLAPorSLOP's own scans** (ClamAV, YARA, capa) on every file.

**What helps most: sign your Windows program.** Defender and Windows' Smart App Control trust
signed programs far more than unsigned ones. Open-source projects can sign for free, see
[Signing](#signing).

**If Defender flags your program by mistake** (common for new, unsigned programs, especially
ones made with Python, AutoHotkey, or packers like UPX):

1. Submit the file at [Microsoft's submission page](https://www.microsoft.com/en-us/wdsi/filesubmission),
   choosing **Software developer** and **Incorrectly detected as malware**. Microsoft usually
   answers within a few days and updates its definitions for everyone. Only you can do this:
   Microsoft has no way for a store to submit for you.
2. Build again (or re-run Slop Check) once they've answered. You can also **Write to SLAPorSLOP
   staff** on the held release, asking them to clear it as a false positive in the meantime.
3. Don't pack your program with UPX or similar tools; that's the most common reason for false
   detections.

### Signing

[SignPath Foundation](https://signpath.org) signs open-source programs for free. Your program is
signed with SignPath Foundation's certificate, and SignPath checks each build came from your
repository on GitHub's runners, so nobody can sign anything else in your name.

1. **Apply** at [signpath.org/apply](https://signpath.org/apply). Your project needs an
   OSI-approved licence, no proprietary parts, and to be actively maintained and released.
   SignPath Foundation reviews applications by hand; it can take a few weeks.
2. **Once accepted,** in SignPath:
   - link your GitHub repository as a **trusted build system** for the project;
   - create a **CI user**, and add its API token to your repository's secrets as
     `SIGNPATH_API_TOKEN` (GitHub → Settings → Secrets and variables → Actions);
   - set the project's **artifact configuration** to sign your own program (Slop Build sends
     the build folder as a zip):

     ```xml
     <?xml version="1.0" encoding="utf-8"?>
     <artifact-configuration xmlns="http://signpath.io/artifact-configuration/v1">
       <zip-file>
         <pe-file path="my-game.exe">
           <authenticode-sign/>
         </pe-file>
       </zip-file>
     </artifact-configuration>
     ```

     Add a `<pe-file>` for each of your own `.exe` and `.dll` files. Don't sign other people's
     files (SignPath Foundation's rules); those keep their own signatures.
3. **In your Slop Build file,** uncomment the SignPath lines (the file SLAPorSLOP gives you has them):

   ```yaml
   jobs:
     slop:
       uses: DocFoxHound/slop-build/.github/workflows/build.yml@v1
       with:
         app: my-game
         slop-url: https://slaporslop.games
         project-type: rust
         signpath-organization-id: 00000000-0000-0000-0000-000000000000
       secrets:
         SIGNPATH_API_TOKEN: ${{ secrets.SIGNPATH_API_TOKEN }}
   ```

If your SignPath policy asks for a person to approve each signature, approve it in SignPath while
the build waits (up to an hour). Your Releases page shows **SIGNED by …** once it works.

Building yourself instead? Use SignPath's
[GitHub Action](https://github.com/signpath/github-action-submit-signing-request) in your own
workflow, or any code-signing certificate you have.

### Signing builds you make yourself

Building somewhere other than GitHub Actions (GitLab, Bitbucket, your own server, your computer)?
Sign each file with an SSH key registered on your account instead:

1. Make an Ed25519 key if you don't have one: `ssh-keygen -t ed25519`.
2. Add its public half (the line in `~/.ssh/id_ed25519.pub`) under **Account → Signing keys**. It
   starts counting **72 hours later**, and you're told when a key is added, so nobody with a
   stolen session can quietly add one and sign a release in your name.
3. For each file, sign it and attach the `.sig` next to it on the release page:

   ```sh
   ssh-keygen -Y sign -f ~/.ssh/id_ed25519 -n slop-release my-game-1.0.0-windows.zip
   ```

SLAPorSLOP checks the signature when it fetches the release, and the SLAPorSLOP app checks it again before
installing. Your Releases page shows **SIGNED BY YOUR KEY**.

### Slop Check

For apps on GitHub not built with Slop Build: add it to every such repository (your AI agent can
commit the file; nothing needs clicking, and your app's **Builds** tab has it ready to add, or says
it's set up once a workflow in the repository uses it). When you publish a GitHub release, Slop Check runs
SLAPorSLOP's checks on your own GitHub Actions minutes, so SLAPorSLOP's servers don't have to:

- **Malware scan:** every file of the release (files in parts are joined back) with SLAPorSLOP's
  scanner image, the same ClamAV, YARA and capa SLAPorSLOP uses;
- **Source check:** licence, monetization, code from outside SLAPorSLOP, online play and packages, at
  the release's commit;
- **Microsoft Defender**, for Windows files, on GitHub's Windows runner, noting whether they're
  signed.

Each job tells SLAPorSLOP with the run's GitHub token; none of them runs anything from your
repository. A public repository's Actions minutes are free; a private one's count toward your
plan (a scan takes a few minutes per file). Add this file to your repository:

```yaml
# .github/workflows/slop-check.yml
name: Slop Check
on:
  release:
    types: [published]
  workflow_dispatch:
    inputs:
      tag:
        description: The release tag to check
jobs:
  check:
    uses: DocFoxHound/slop-build/.github/workflows/check.yml@v1
    permissions:
      contents: read
      id-token: write
    with:
      tag: ${{ inputs.tag }}
      app: my-game                     # your store address
      slop-url: https://slaporslop.games   # the SLAPorSLOP site
```

SLAPorSLOP only accepts the results from your app's own repository, from its own unchanged
workflow and scanner image. If you published before adding it, run it by hand from the
repository's **Actions** tab (**Run workflow**, with the release's tag); whatever doesn't come,
SLAPorSLOP does itself, only slower.
Repositories that aren't on GitHub can't run it yet: their Windows builds go on hold waiting for
Defender's check. **Write to SLAPorSLOP staff** on the release and they look at it by hand, so
expect a longer wait.

## Slop Pulse (player counts)

Optional, recommended for games. With Pulse, your store page shows **N playing now** and the
**peak this month**, and players' playtime makes their ratings count more. Not for
[browser games](#browser-games): Play gets no Pulse token, and their players' votes count the days
they played. Pulse also gives your History its "busiest moment each day". Players per day, first
plays and library adds are counted for every public app (not dedicated servers), with or without
Pulse; like Pulse, players per day and first plays count only players who share their playtime.

**How it works.** When a signed-in player starts your game from the SLAPorSLOP desktop app, the app sets
three environment variables for your game:

| Variable | Meaning |
|---|---|
| `SLOP_PULSE_TOKEN` | A one-time token for this play session |
| `SLOP_PULSE_URL` | Where to send pings, e.g. `https://slaporslop.games/v1/pulse` |
| `SLOP_PULSE_INTERVAL` | Seconds between heartbeats (60) |

Your game sends the token, and nothing else, as JSON `{"token": "<SLOP_PULSE_TOKEN>"}`:

| Request | When |
|---|---|
| `POST {SLOP_PULSE_URL}/start` | Once, when the game starts |
| `POST {SLOP_PULSE_URL}/heartbeat` | Every `SLOP_PULSE_INTERVAL` seconds while running |
| `POST {SLOP_PULSE_URL}/end` | When the game quits (optional) |

Every call answers `204 No Content`. `422` means the token is unknown, expired or ended: stop
sending. If the variables aren't set (the game wasn't started from SLAPorSLOP, or the player turned off
"Share my playtime"), do nothing. **Never send anything else**: no device IDs, no gameplay data.
The token must be used within 15 minutes of launch, and a session ends after 10 minutes without a
heartbeat. Each account counts once, however many copies it runs.

Pick the snippet for your language and call it once at startup. Each is complete and has no
dependencies beyond the standard library unless noted.

**Python**

```python
import json, os, threading, time, urllib.error, urllib.request

def start_slop_pulse():
    token, url = os.environ.get("SLOP_PULSE_TOKEN"), os.environ.get("SLOP_PULSE_URL")
    every = int(os.environ.get("SLOP_PULSE_INTERVAL", "60"))
    if not token or not url:
        return

    def post(path):
        req = urllib.request.Request(f"{url}/{path}", data=json.dumps({"token": token}).encode(),
                                     headers={"Content-Type": "application/json"}, method="POST")
        try:
            with urllib.request.urlopen(req, timeout=10) as res:
                return res.status
        except urllib.error.HTTPError as e:
            return e.code
        except OSError:
            return None  # offline: try again next time

    if post("start") != 204:
        return

    def beat():
        while True:
            time.sleep(every)
            if post("heartbeat") == 422:
                return

    threading.Thread(target=beat, daemon=True).start()
```

**JavaScript / TypeScript (Node 18+, Electron, Tauri's Node side)**

```js
export async function startSlopPulse() {
  const { SLOP_PULSE_TOKEN: token, SLOP_PULSE_URL: url } = process.env;
  const every = Number(process.env.SLOP_PULSE_INTERVAL ?? 60) * 1000;
  if (!token || !url) return;
  const post = (path) =>
    fetch(`${url}/${path}`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ token }),
    }).then((r) => r.status, () => 0);
  if ((await post("start")) !== 204) return;
  const timer = setInterval(async () => {
    if ((await post("heartbeat")) === 422) clearInterval(timer);
  }, every);
  timer.unref?.();
}
```

**Rust** (with [`ureq`](https://crates.io/crates/ureq) and `serde_json`)

```rust
pub fn start_slop_pulse() {
    let (Ok(token), Ok(url)) = (std::env::var("SLOP_PULSE_TOKEN"), std::env::var("SLOP_PULSE_URL")) else {
        return;
    };
    let every: u64 = std::env::var("SLOP_PULSE_INTERVAL").ok().and_then(|s| s.parse().ok()).unwrap_or(60);
    let post = move |path: &str| ureq::post(&format!("{url}/{path}")).send_json(serde_json::json!({ "token": token })).is_ok();
    std::thread::spawn(move || {
        if !post("start") {
            return;
        }
        loop {
            std::thread::sleep(std::time::Duration::from_secs(every));
            post("heartbeat");
        }
    });
}
```

**Go**

```go
func StartSlopPulse() {
	token, url := os.Getenv("SLOP_PULSE_TOKEN"), os.Getenv("SLOP_PULSE_URL")
	if token == "" || url == "" {
		return
	}
	every, err := strconv.Atoi(os.Getenv("SLOP_PULSE_INTERVAL"))
	if err != nil || every <= 0 {
		every = 60
	}
	body, _ := json.Marshal(map[string]string{"token": token})
	post := func(path string) int {
		res, err := http.Post(url+"/"+path, "application/json", bytes.NewReader(body))
		if err != nil {
			return 0
		}
		res.Body.Close()
		return res.StatusCode
	}
	go func() {
		if post("start") != 204 {
			return
		}
		for range time.Tick(time.Duration(every) * time.Second) {
			if post("heartbeat") == 422 {
				return
			}
		}
	}()
}
```

**C# (.NET, Unity, Godot C#)**

```csharp
public static class SlopPulse
{
    public static async void Start()
    {
        var token = Environment.GetEnvironmentVariable("SLOP_PULSE_TOKEN");
        var url = Environment.GetEnvironmentVariable("SLOP_PULSE_URL");
        if (string.IsNullOrEmpty(token) || string.IsNullOrEmpty(url)) return;
        var every = int.TryParse(Environment.GetEnvironmentVariable("SLOP_PULSE_INTERVAL"), out var s) ? s : 60;
        using var http = new System.Net.Http.HttpClient();
        async Task<int> Post(string path)
        {
            try
            {
                var body = new System.Net.Http.StringContent($"{{\"token\":\"{token}\"}}", System.Text.Encoding.UTF8, "application/json");
                return (int)(await http.PostAsync($"{url}/{path}", body)).StatusCode;
            }
            catch { return 0; }
        }
        if (await Post("start") != 204) return;
        while (true)
        {
            await Task.Delay(every * 1000);
            if (await Post("heartbeat") == 422) return;
        }
    }
}
```

**Godot 4 (GDScript)**: add this as an autoload (Project → Project Settings → Globals).

```gdscript
extends Node

var token := OS.get_environment("SLOP_PULSE_TOKEN")
var url := OS.get_environment("SLOP_PULSE_URL")

func _ready() -> void:
	if token.is_empty() or url.is_empty():
		return
	var every := OS.get_environment("SLOP_PULSE_INTERVAL")
	var timer := Timer.new()
	timer.wait_time = float(every) if every.is_valid_int() else 60.0
	timer.timeout.connect(func(): _post("heartbeat"))
	add_child(timer)
	_post("start")
	timer.start()

func _post(path: String) -> void:
	var http := HTTPRequest.new()
	add_child(http)
	http.request_completed.connect(func(_r, _code, _h, _b): http.queue_free())
	http.request(url + "/" + path, ["Content-Type: application/json"], HTTPClient.METHOD_POST,
		JSON.stringify({"token": token}))
```

**Unreal Engine 5 (C++)**: add `"HTTP"` to your module's `Build.cs`, and call
`FSlopPulse::Start()` once, from your GameInstance's `Init()`. (SLAPorSLOP's tests don't have Unreal,
so this one isn't compiled by them; the C++ above is.)

```cpp
#include "HttpModule.h"
#include "Interfaces/IHttpRequest.h"
#include "Containers/Ticker.h"
#include "HAL/PlatformMisc.h"

class FSlopPulse
{
public:
    static void Start()
    {
        const FString Token = FPlatformMisc::GetEnvironmentVariable(TEXT("SLOP_PULSE_TOKEN"));
        const FString Url = FPlatformMisc::GetEnvironmentVariable(TEXT("SLOP_PULSE_URL"));
        if (Token.IsEmpty() || Url.IsEmpty()) return;
        const FString Every = FPlatformMisc::GetEnvironmentVariable(TEXT("SLOP_PULSE_INTERVAL"));
        const float Seconds = Every.IsNumeric() ? FCString::Atof(*Every) : 60.f;
        Post(Url, Token, TEXT("start"));
        FTSTicker::GetCoreTicker().AddTicker(FTickerDelegate::CreateLambda([Url, Token](float)
        {
            Post(Url, Token, TEXT("heartbeat"));
            return true;
        }), Seconds);
    }

private:
    static void Post(const FString& Url, const FString& Token, const TCHAR* Path)
    {
        TSharedRef<IHttpRequest, ESPMode::ThreadSafe> Request = FHttpModule::Get().CreateRequest();
        Request->SetURL(Url + TEXT("/") + Path);
        Request->SetVerb(TEXT("POST"));
        Request->SetHeader(TEXT("Content-Type"), TEXT("application/json"));
        // The token is URL-safe base64: nothing to escape.
        Request->SetContentAsString(FString::Printf(TEXT("{\"token\":\"%s\"}"), *Token));
        Request->ProcessRequest();
    }
};
```

**Testing it.** Launch your game from the SLAPorSLOP desktop app while signed in, then watch your store
page's "playing now", or check by hand:

```sh
curl -i -X POST "$SLOP_PULSE_URL/start" -H 'Content-Type: application/json' -d "{\"token\":\"$SLOP_PULSE_TOKEN\"}"
```

## Sign in with SLAPorSLOP

Optional, for games that have their own accounts. Players who launch your game from SLAPorSLOP are
signed in to it with their SLAPorSLOP account, with nothing to type: your game's server learns who's
playing and can make their game account the first time, then sign them in every time after.
It works for browser games too, and for copies started outside SLAPorSLOP, through the usual
"Sign in with…" button: it's standard OpenID Connect, so ready-made sign-in libraries work.

**What your game learns:** an ID for the player that only your game gets (each game gets a
different one, so makers can't match players across games), the name they show everyone, their
picture, and which of their SLAPorSLOP friends have also signed in to **your** game (using their
per-game IDs, for Join game, Invite to game, and Recently played with). **Never** their email,
their real SLAPorSLOP account ID, friends who haven't played your game, their country or age, or
whether they donated. Players change their names: key your accounts on the ID.

**You need a server.** The secret that swaps a code for the player must stay on a computer you
control. A game without a server can't check who's playing, and a secret inside the game's files
isn't secret: anyone could read it.

**Turning it on.** On your app's Settings tab, **Sign in with SLAPorSLOP** → **Turn on**. You get
your game's **client ID** and **client secret**; the secret is shown once, so put it in your
server's settings straight away (**Make a new secret** replaces it; the old one stops working at
once). For the browser's way in, add your **return addresses** there too: `https://` addresses,
or `http://127.0.0.1/…` (any port) for a program on the player's computer. Not for dedicated
servers: their game signs players in.

**The player says yes once.** The first time they play, SLAPorSLOP asks: *Let <your game> sign you
in as <their name>?* After a yes, every launch signs them in. After a no, nothing is sent; they
can change their answer on their account page, or by signing in to your game with the browser.

### From the SLAPorSLOP app: `SLOP_SIGNIN_CODE`

When a player who said yes starts your game from the SLAPorSLOP desktop app, the app sets
`SLOP_SIGNIN_CODE`: a one-time code. Your game sends it to **your own server**, which swaps it:

```sh
curl -u "$CLIENT_ID:$CLIENT_SECRET" https://slaporslop.games/v1/game-signin/token \
  -d grant_type=authorization_code -d "code=$SLOP_SIGNIN_CODE"
```

```json
{
  "access_token": "…", "token_type": "Bearer", "expires_in": 3600,
  "id_token": "eyJ…", "scope": "openid profile",
  "player": {
    "id": "6f1c2b9e-…",
    "name": "Pat",
    "picture": "https://slaporslop.games/v1/game-signin/pictures/6f1c2b9e-…?v=…"
  }
}
```

`player.id` is the player's ID in your game: make their account with it the first time, and sign
them in to that account every time after. `picture` is absent when they have none. The answer
comes straight from SLAPorSLOP to your server, so you can use `player` as it is; the `id_token`
says the same, signed, for sign-in libraries.

A code works **once**, and within **15 minutes** of the launch. Swap it on your server, never in
the game. Without `SLOP_SIGNIN_CODE` (the player said no, isn't signed in to SLAPorSLOP, has an
older SLAPorSLOP app, or started the game some other way), use your own sign-in or the browser's
way below.

A game server in Python, standard library only:

```python
import base64, json, urllib.error, urllib.parse, urllib.request

SLOP = "https://slaporslop.games"  # always your setting, never an address the game sends
CLIENT_ID, CLIENT_SECRET = "slopgame_…", "slopgs_…"  # from your server's settings

def slop_player(code):
    """The player a code from the game is for, or None."""
    body = urllib.parse.urlencode({"grant_type": "authorization_code", "code": code}).encode()
    auth = base64.b64encode(f"{CLIENT_ID}:{CLIENT_SECRET}".encode()).decode()
    req = urllib.request.Request(f"{SLOP}/v1/game-signin/token", body,
                                 {"Authorization": f"Basic {auth}"})
    try:
        with urllib.request.urlopen(req, timeout=10) as res:
            return json.load(res)["player"]  # {"id", "name", "picture"}
    except urllib.error.HTTPError:
        return None  # wrong, used or expired: use your own sign-in
```

Node.js (18 or newer):

```js
async function slopPlayer(code) {
  const res = await fetch("https://slaporslop.games/v1/game-signin/token", {
    method: "POST",
    headers: { Authorization: "Basic " + btoa(`${CLIENT_ID}:${CLIENT_SECRET}`) },
    body: new URLSearchParams({ grant_type: "authorization_code", code }),
  });
  return res.ok ? (await res.json()).player : null;
}
```

### From the browser: OpenID Connect

For browser games, a **Sign in with SLAPorSLOP** button on your site, or a game started outside
SLAPorSLOP (open the browser, with a return address on `http://127.0.0.1`). Give your sign-in
library the issuer and your client ID and secret; it finds the rest:

| | |
|---|---|
| Issuer | `https://slaporslop.games/v1/game-signin` |
| Discovery | `https://slaporslop.games/v1/game-signin/.well-known/openid-configuration` |
| Flow | Authorization code, `scope=openid profile` |
| Client authentication | `client_secret_basic` or `client_secret_post` |
| ID tokens | RS256, keys at `…/v1/game-signin/jwks` |
| User info | `GET …/v1/game-signin/userinfo` with the access token |

The authorization request needs **PKCE** (`code_challenge` with `code_challenge_method=S256`) or
an OpenID `nonce`; most libraries send both. A player who's signed in to SLAPorSLOP and has said
yes comes straight back with a code, without seeing a page; otherwise SLAPorSLOP asks them to sign
in and answer. `prompt=none` never shows a page (`login_required` or `consent_required` instead);
`prompt=consent` always asks. A player who says no comes back with `error=access_denied`.

The code is swapped exactly as above, with `redirect_uri` and your `code_verifier` too. If you
read the ID token yourself, check its signature against the keys, `iss`, `aud` (your client ID)
and `exp`, and the `nonce` if you sent one. `sub` is the player's ID in your game.

### Answers and errors

| Answer | Meaning |
|---|---|
| `401` `invalid_client` | The client ID or secret is wrong (or sign-in was turned off) |
| `400` `invalid_grant` | The code is wrong, used, expired, for another game, or the player took back their yes |
| `400` `invalid_request` | Something's missing, e.g. the `code_verifier` |
| `429` | Too many requests from your server's address (600 a minute): wait as `Retry-After` says |

Using a code twice ends the access token its first use gave. The access token reads the player's
current name and picture for an hour (`userinfo`); after that, a new launch or sign-in gives a new
one. Turning sign-in off there stops the client ID and secret at once; players' IDs
stay the same if you turn it on again.

**Testing it.** Turn it on, say yes as a player, and launch your game from the SLAPorSLOP app: your
game sees `SLOP_SIGNIN_CODE`. To try the swap by hand, print the code and run the `curl` above
within 15 minutes.

### Friends, Join Game, Invites & Recently Played With

Once your game has a player's Bearer `access_token` from `/v1/game-signin/token`, it can integrate
directly with SLAPorSLOP's friends list (all endpoints use `Authorization: Bearer <access_token>`
and pairwise per-game `player_id`s — never real SLAPorSLOP account IDs):

| Endpoint | Purpose |
|---|---|
| `GET /v1/game-signin/friends` | Returns the player's SLAPorSLOP friends who have also signed in to your game (`id`, `name`, `picture`, `playing_this_game`, `status`, `joinable`, `join_code`) |
| `PUT /v1/game-signin/presence` | Publishes live presence so friends see **Playing &lt;Your Game&gt;** and a **Join game** button on SLAPorSLOP: `{"status": "In lobby (2/4)", "join_code": "ROOM-7492", "joinable_by": "friends" \| "invite_only" \| "none"}`. Expires after 5 minutes; refresh every ~2 minutes while in a match/lobby, and call `DELETE /v1/game-signin/presence` when leaving |
| `POST /v1/game-signin/invites` | Sends an **Invite to game** notification to a friend in your game: `{"to_player_id": "…", "join_code": "ROOM-7492", "message": "Join our squad!"}` (`GET /v1/game-signin/invites` lists pending incoming invites for in-game popups) |
| `POST /v1/game-signin/recent-players` | Records people this player just played with: `{"player_ids": ["…", "…"]}` (up to 32 per-game IDs). Both players immediately see each other under **Recently played with** on SLAPorSLOP with a one-click **+ Add friend** button |

**Receiving a Join Game / Invite launch:**

- **Browser games:** SLAPorSLOP opens your play address with `?slop_join=<join_code>`. Read it on
  startup (`new URLSearchParams(location.search).get("slop_join")`) and connect straight to that
  lobby or room.
- **Desktop games:** SLAPorSLOP launches your game with the `SLOP_JOIN_CODE` environment variable
  set to the friend's `join_code`. Check `SLOP_JOIN_CODE` at startup to join their lobby directly.

Players who have active presence with a `join_code` can also click **Invite to game** directly from
SLAPorSLOP's Friends page or Friends & Chat dock to invite any of their SLAPorSLOP friends — even
friends who haven't launched your game yet.

## Checklist for agents

To prepare someone's project for SLAPorSLOP, in order. Steps marked **(person)** always need the
project owner; steps marked **(token)** are yours if the owner gave you a SLAPorSLOP token, and theirs
if not.

**Before there's an account (no token needed):** check the project with plain GET requests; each
answer is JSON with a one-line `summary`, and nothing is saved:

- `GET /v1/check/repository?url=https://github.com/OWNER/REPO` on this site: a readiness report
  at the default branch's newest commit: the licence (and whether it's OSI-approved), a dry run of
  the pictures check (every problem in `.slop/media.json`, plus a missing icon or thumbnail), and
  the builds (`.github/workflows/slop.yml`, or the newest GitHub release's files against the
  platforms). Each item in `findings` has a `severity` (`must`, `should`, `recommended`), the
  `problem`, and an `instruction` to follow; `passed` and `not_checked` say what was and wasn't
  covered (the source check still runs on every release). Fix `must`
  first, commit and push, then check again; a report is kept for 5 minutes per commit.
- `GET /v1/check/store-address?slug=my-game`: whether the store address is valid and free, and a
  free one if it isn't. Use the same address as `app` in `slop.yml`. Addresses aren't held until
  the store page is created.

GitHub repositories only so far (other hosts are checked after the store page is created). Each
client gets 20 repository checks an hour; a 429 or 503 answer says when to try again.

**A browser game** (it runs on the person's own website; see [Browser games](#browser-games)):
steps 0, 1, 3, 7, 9 and 10 apply, and the repository check's findings about builds don't. Instead
of steps 2, 4, 5, 6 and 8: put the game on an https site built from the repository (GitHub Pages
is free), create the store page with `kind` `game` and `platforms` `["browser"]`, and give its
address with `submit_play_address` (or, in a [handoff link](#hand-the-person-one-link),
`play_address`). Its checks take seconds; then the owner publishes it.

0. **Get connected first** if you don't have SLAPorSLOP's tools (`maker_guide`, `create_store_page`,
   `check_pictures`, `submit_play_address`, `submit_release`…) or an access token yet. **Do not tell
   the owner to manually create the app, copy-paste store fields, click Check Media, or submit the
   release.**
   - **Fastest way (zero config — OAuth Device Flow):** call
     `POST https://slaporslop.games/v1/oauth/device` with
     `{"client_name":"<your name>","scope":"read publish publish_live"}`, hand the owner
     `verification_uri_complete` to open and click **Approve** (they can sign up with GitHub/GitLab
     and accept the Publisher Agreement on that same flow), and poll
     `POST https://slaporslop.games/v1/oauth/token` every 5 seconds with
     `grant_type=urn:ietf:params:oauth:grant-type:device_code&device_code=<device_code>`. Use the
     returned `access_token` (`slopmk_…`, never printed in chat!) with `Authorization: Bearer …` on
     SLAPorSLOP's REST API (`/v1/…`) or `/mcp`.
   - **Or connect MCP:** see [Working with your AI agent](#working-with-your-ai-agent) or
     Account → AI agents (`/account/agents`) for per-tool `/mcp` commands.
   - Once connected, execute steps 7–10 yourself. If the owner approved **live publishing**
     (`publish_live`), also call `publish_release` (`POST /v1/apps/{slug}/releases/{id}/publish`)
     and `put_in_store` (`POST /v1/apps/{slug}/list`) once checks turn `ready`; if not, hand them
     the link to press **Publish** and **Put it in the store**. Only if the owner declines OAuth,
     build a pre-filled [handoff link](#hand-the-person-one-link) (`/publish/new#fill=…`) rather
     than asking them to copy-paste fields.
1. Confirm the project is open source in a Git repository, and that it has a `LICENSE` file with an
   OSI-approved licence. If not, ask the owner which licence to use; don't choose one for them. If
   the owner has no repository or GitHub account yet (many people who build with AI don't),
   follow [Starting from nothing](/start.md#starting-from-nothing-no-github-yet) first.
2. Make sure the project builds to a runnable program for each target platform, from a clean
   checkout, with a single command. Note the program's path relative to the build folder.
3. If the project talks to servers or other players, or loads mods, saves or levels: follow
   [Online play and mods](#online-play-and-mods), and copy that section into the project's
   agent instructions (`AGENTS.md` or similar). Replace anything that runs downloaded code,
   updates the app itself, or uses an unsafe data format.
4. If the app keeps anything on the player's computer (saves, settings, logs): keep it in
   `SLOP_SAVE_DIR` when that's set, as in [Saves and sandbox mode](#saves-and-sandbox-mode), as
   plain data, and nowhere else. Read the variable; never hard-code the folder's path. Then the
   owner can tick "Works in sandbox mode". SLAPorSLOP's source check looks for `SLOP_SAVE_DIR` (or
   Godot's `user://`) in every release.
5. Add Slop Pulse to games (optional but recommended): pick the snippet above for the project's
   language and call it once at startup. Send nothing but the token.
6. Find where the repository lives (`git remote get-url origin`) and follow
   [Where your repository lives](#where-your-repository-lives-github-gitlab-or-bitbucket).
   **On GitHub:** either publish a GitHub release with the files the store page's platforms need
   (Option A; archives need the program path, which the owner enters on SLAPorSLOP) **and commit
   [Slop Check](#slop-check)** at `.github/workflows/slop-check.yml` (with a token,
   `slop_build_setup` gives it as `check_workflow`), or add `.github/workflows/slop.yml`
   (Option B, which needs no Slop Check) with `app` set to the store address the
   owner will use, `slop-url` set to the SLAPorSLOP site, and `project-type` set to the one that
   fits the project: `rust`, `go`, `godot`, `unity`, `dotnet`, `python`, `electron`, `tauri` or
   `web` (the table under **Project types** above says what each builds and needs), or `custom`
   for anything else (with `build-command`, `output-dir` and `exec`). With a token,
   `slop_build_setup` gives the file filled in for the repository. For private repositories without
   GitHub Enterprise, add `sign: false`. **On GitLab, Bitbucket or elsewhere:** set up Option C
   with the owner's registered signing key (a `.sig` beside each file) and submit by hand; there's
   nothing SLAPorSLOP-specific to commit, and SLAPorSLOP's own servers run the checks. For
   Option A, name files so the version is the only part that changes between releases
   (e.g. `game-1.0.0-windows.zip`), so SLAPorSLOP can pick up later releases by itself.
7. **(token)** Create the store page (`create_store_page`, or **Publish → New app** on the
   website; without a token, [hand the person one link](#hand-the-person-one-link) that fills the
   form in) with the same store address, the repository URL, licence, type, stage, age rating,
   tags, and **Online** if the project connects to anything (see step 3). Write the description
   from the repository. If a tool answers `terms_required` (the Publisher Agreement changed
   since the owner accepted it), tell them it's waiting for them on SLAPorSLOP under **Account → AI
   agents** (the website also shows it when they next publish), wait until they've accepted it,
   then carry on. Once the page exists, run `check_source` on what's pushed (the full commit
   SHA from `git rev-parse HEAD`; on GitHub, leaving it out checks the default branch's newest)
   and fix every `must` item before the first release: it's SLAPorSLOP's source check with nothing
   submitted, so the release doesn't come back for it.
8. Option A: **(token)** submit the GitHub release (`submit_github_release`, or on the website
   under **Releases → Send a release**).
   Option B: push to the main branch (or a `v*` tag) and check the run in the Actions tab.
9. **(token)** Follow the first release (`list_releases`, `get_fixes`; on the website **Publish**
   or the **Releases** tab) until it has passed its checks (status `ready`), and fix what
   SLAPorSLOP's checks find: a release with anything in its `must_fix` can't be published until
   that's fixed (or SLAPorSLOP staff allow it, after the owner asks them with
   `write_to_staff_about_release`). If it's on hold, `release_hold` says why in plain words and what can be
   done (`rescan_release`, or `write_to_staff_about_release` with what the owner agrees to say).
   Then tell the owner to press **Publish** on the Releases page and, the first time, **Put it in
   the store** on its Overview: an agent can't do either. Later releases go the same way.
10. Optional but recommended, ideally before step 8: add `.slop/media.json` with a square icon
   (512×512 PNG, `"icon": "icon.png"`), a 920×430 thumbnail and some screenshots (see
   [Pictures and videos](#pictures-and-videos)), push it, and run `check_pictures` (or have the
   owner press **Check my repository now** on the **Store page** tab). An agent can capture
   screenshots from the running app if the owner wants, and can make the icon from the app's own
   art: its logo, a character, or a square crop of a screenshot. Never invent an icon that shows
   something the app doesn't have, or that suggests another game or brand; if there's nothing
   suitable, leave the icon out and tell the owner (SLAPorSLOP crops the thumbnail until there is one).
   `get_fixes` and `check_repository` list a missing icon under `recommendations`; it never
   blocks a release. Leave the gallery order to the owner; they set it on the website.

Facts an agent may need:

- Anyone can check a repository or a store address without an account:
  `/v1/check/repository?url=…` and `/v1/check/store-address?slug=…` (JSON, a `summary` first,
  nothing saved).
- Pictures live in the repository under `.slop/`, listed in `.slop/media.json`; SLAPorSLOP reads them
  at one commit (`check_pictures`, and at each release) and a person reviews each new set
  (publishing waits for that). The
  icon: `"icon": "icon.png"`, square PNG/JPEG/WebP, 256×256 to 1024×1024 (512×512 is best), up to
  4 MB. The thumbnail: 920×430 is best (at least 460×215). Screenshots: at least 320×180. Up to 20
  gallery items, 8 MB each.
- Store addresses: 3–60 lowercase letters, numbers and single dashes. Unique: if one is taken, SLAPorSLOP's answer
  names a free one (`that address is taken; my-game-2 is free`). The name itself needn't be unique.
- Versions: up to 40 characters of letters, numbers, `.`, `_`, `+` and `-`, starting with a letter
  or number (e.g. `1.2.0`, `build.17`).
- Store page platforms (the `platforms` field): `windows`, `linux`, `linux-deb`, `linux-rpm`.
  `linux` needs `linux-deb` and/or `linux-rpm`. Every release includes one file for each, and no
  others. Or `browser` alone: a browser game, whose releases have no files, only a `play_address`.
- Files by platform: `windows` → `archive`, a `.zip`; `linux` → `archive`, a `.tar.gz` (or
  `.tgz`); `linux-deb` → `installer`, a `.deb`; `linux-rpm` → `installer`, an `.rpm`. Archives
  need the program path; packages don't.
- A release can't reuse a version. Up to three releases can be being checked or on hold at once.
- Tags become versions with a leading `v` removed when a digit follows (`v1.2.0` → `1.2.0`).
- The program path inside an archive must be relative, use `/`, and not contain `..`. Archives
  may not contain symbolic links.

## Questions

**Can my app be closed source?** No. Every app on SLAPorSLOP links its source.

**Can I charge for my app or sell things in it?** No. Apps on SLAPorSLOP are free and sell nothing.
Players can donate to you if you turn donations on; donations unlock nothing.

**Does SLAPorSLOP host my builds?** No. They stay on your release page; SLAPorSLOP records each file's hash
and players' apps download from you and check it.

**What if I don't use GitHub?** Use Option B with your host's releases. Slop Build and maker
signatures are GitHub-only for now.

**Can my game play in the browser instead of being downloaded?** Yes, if it runs on your own
website: see [Browser games](#browser-games).

**Do I need Pulse?** No. It's what powers player counts, and players' playtime makes their votes
count more, so it's worth the few lines.
