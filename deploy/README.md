# The test server and production

SLAPorSLOP runs in two places:

- **The test server**, **https://slop.188-68-41-241.sslip.io** (this machine), deploys every
  push to the `dev` branch by itself, within minutes. No GitHub involved.
- **Production**, **https://slaporslop.games** (its own server, "Production" below), deploys only
  commits on `main` that passed every check on GitHub and that the owner approved.

## How changes ship

```
push to dev ──► the test server: build → deploy → build "Slop Dev" for Linux and
             │   Windows here → installed Slop Dev apps offer the update     ~5–10 min
             └─► GitHub's pipeline (.github/workflows/pipeline.yml) on dev: all checks
                 and the Windows build on GitHub's runners, never production  ~30 min

dev → main ──► (promote.sh: only once dev's run passed) GitHub's pipeline on main:
               the checks pass at once (same commit), the Windows "SLAPorSLOP" app built
               → ⏸ Approve "production" (a GitHub environment with a required reviewer)
               → production deploys → its Windows app is published → SLAPorSLOP apps update
```

1. **Work lands on `dev`.** Push signed commits there ("Signed commits", below). Within two
   minutes the test server's `update.sh` fetches it, builds it **without the tests** (they run on
   GitHub) in about 3 minutes, snapshots the database, switches over, restarts and rolls
   back if it isn't healthy. If the app changed, it then builds the **Slop Dev** desktop app for Linux and Windows
   on this machine and publishes it here ("The desktop app", below). At the same time **GitHub
   runs the pipeline on dev**: `checks` runs the same tests, lints, builds and browser tests the
   deploy's old test mode ran (`deploy/build/build.sh` in the `deploy/build/Containerfile` image,
   against a Postgres service), and `build-windows` builds the Windows installer, about 30
   minutes; a newer push to dev replaces the older run. A failure shows on the run page with the
   failing test, its error and line, and the run's summary has the details (for a browser test,
   the page as it was); fix it on dev. A test (Rust or browser) that failed once and passed on its
   retry doesn't fail the run but is named there as a warning: fix it too, it may be a real bug.
   To see a failure here in minutes rather than push again: `deploy/ci-local.sh` runs the same
   checks in the same container (`--e2e-only` for just the browser tests). Every night the
   **Order check** workflow also runs the browser tests reversed and shuffled, to catch tests that
   depend on what ran before them.
2. **When dev is good, send it on**, a few changes at a time rather than each one (urgent
   fixes aside): every release costs an approval, a Windows build and, once the app is signed,
   about three of the month's code signings (docs/CODE-SIGNING.md, "The signing allowance"). From
   your own checkout, with your GitHub access,

   ```sh
   cd /srv/Development/Projects/slop
   deploy/promote.sh     # shows what's new on dev, asks, fast-forwards main to dev and pushes it
   ```

   It refuses anything that isn't a fast-forward, so main only ever gets commits that are already
   on dev, and it refuses until dev's pipeline run for that exact commit has passed
   (`--without-checks` skips that, for emergencies only). It also shows the month's signing
   allowance and, once signing is on, refuses a release that would go over it
   (`--over-allowance` sends it anyway, built unsigned). Don't merge dev into main on GitHub instead: GitHub's merge, squash and rebase buttons
   all make new commits, signed by GitHub rather than by you, and production refuses commits that
   aren't signed by a key in its `allowed_signers`.
3. **GitHub runs the pipeline** on the push to main (https://github.com/DocFoxHound/slop/actions):
   `checks` passes at once, because the same commit passed them on dev (it runs them in full if
   it can't find that run), while `build-windows` builds production's Windows installer. About
   10–15 minutes.
4. **Approve.** The run then waits at the `production` job: open it, **Review deployments**, tick
   **production**, **Approve and deploy**. The job moves the annotated tag `production` to the
   commit (refusing to take production back to an older one), production's `update.sh` deploys it
   within a few minutes, and once slaporslop.games runs it the job uploads the Windows installer
   there. Reject it, or just leave it, and nothing changes; a later approved run ships everything
   up to its own commit.

### Setting up GitHub (once)

Do step 2 before `pipeline.yml` first reaches main: GitHub creates an environment a job names if
it doesn't exist yet, with no reviewers, and that first run would ship without asking.

1. **The `dev` branch:** `git push origin main:refs/heads/dev`. Optionally make it the default
   branch (**Settings → General → Default branch**) so pull requests and clones start from it.
2. **The `production` environment:** **Settings → Environments → New environment**, name it
   `production`, **Configure environment**. Tick **Required reviewers** and add yourself
   (DocFoxHound); leave **Prevent self-review** off while you're the only reviewer. Under
   **Deployment branches and tags** choose **Selected branches and tags → Add deployment branch or
   tag rule**, `main`. **Save protection rules.** No environment secrets are needed: the upload to
   slaporslop.games is authenticated with the job's GitHub OIDC token, which names the environment.
3. **Actions:** **Settings → Actions → General**. Actions permissions: **Allow DocFoxHound, and
   select non-DocFoxHound, actions and reusable workflows** with **Allow actions created by
   GitHub** ticked (the pipeline uses only `actions/*`, pinned by commit), or allow all.
   **Workflow permissions: Read repository contents and packages permissions** (the production
   job asks for write access to push the tag itself); leave **Allow GitHub Actions to create and
   approve pull requests** off. For forks, keep **Require approval for all external
   contributors** (the pipeline doesn't run on pull requests anyway).
4. **Rules on main and tags** (**Settings → Rules → Rulesets**, or branch protection): `promote.sh`
   pushes main directly and the production job pushes the `production` tag with the run's own
   token, so don't require pull requests or status checks on main for yourself, and don't put a
   rule on the `production` tag that GitHub Actions can't bypass. Do block force-pushes and
   deletion on main.

## What runs

| Unit (systemd, user `brian`) | What it does |
|---|---|
| `slop-pg.service` | Production Postgres in podman (`~/.config/containers/systemd/slop-pg.container`, `127.0.0.1:5433`); data in the `slop-pg-data` volume. The `slop_prod` database and role, and `slop_sim`. Its superuser `slop` has a random password (`~/.config/slop/pg-superuser`); maintenance uses it through `podman exec` |
| `slop-pg-dev.service` | Development and test Postgres (`slop-pg-dev.container`, `127.0.0.1:5434`, user `slop:slop`); tests create their throwaway databases here, never in the production cluster. Install: copy `deploy/systemd/slop-pg-dev.container` to `~/.config/containers/systemd/` and `systemctl --user daemon-reload && systemctl --user start slop-pg-dev` |
| `slop-api.service` | The API, the website (`SLOP_WEB_DIR`) and the release fetcher, on `127.0.0.1:8090` |
| `slop-sim-pulse.service` | The simulated store's live players (below, "The simulated store"), refreshed every minute. Restarted with each deploy |
| `slop-backup.timer` → `slop-backup.service` | Every night at 03:30 UTC, `slop-backup`: the `slop_prod` database, roles and `~/.config/slop` into `~/slop-backups` (below) |
| `slop-restore-check.timer` → `slop-restore-check.service` | Every Sunday, restores the newest backup into a scratch database and compares it with the live one |
| `slop-scan-update.timer` → `slop-scan-update.service` | Every six hours, fresh ClamAV signatures and YARA-Forge rules for the release scanner (below), in the `slop-scan-db` volume |
| `slop-deploy.timer` → `slop-deploy.service` | Every two minutes, `update.sh` in build mode (the drop-in `slop-deploy.service.d/test-server.conf`, from `deploy/systemd/slop-deploy-test-server.conf`): if `dev` has a new commit, build it (no tests), snapshot the database, switch over, restart, and roll back if it isn't healthy. A failing commit is skipped (marked in `~/slop-deploy/builds/failed-<sha>`) until the next push |
| `slop-desktop-linux@<commit>.service`, `slop-desktop-windows@<commit>.service` | Started by a deploy that changed the app: build the Slop Dev app for Linux (`.deb`, `.rpm`) and Windows (cross-compiled) and publish them here ("The desktop app") |

Caddy (`/etc/caddy/Caddyfile.d/slop.caddyfile`) serves it with a Let's Encrypt certificate. The
server's own `*.happysrv.de` name can't get certificates (the host's customers share, and have
used up, Let's Encrypt's weekly limit), so the deployment uses an `sslip.io` name, which resolves
to the IP in it. Use a real domain when there is one.

Settings and keys are in `~/.config/slop/slop.env` (mode 600; never committed). Behind Caddy it
must include `SLOP_CLIENT_IP_HEADER=x-forwarded-for` (Caddy replaces any value the visitor sends),
or every visitor shares one rate limit; the admin panel raises an alert when it's missing. The release
signing key's public half, which desktop builds trust, is in `~/.config/slop/desktop-build.env`.

**The deploy's modes.** `update.sh` is the same file on both servers and picks its mode from
`SLOP_DEPLOY_MODE`: `build` here (with `SLOP_DEPLOY_BRANCH=dev`), `production` in production
(with `SLOP_DEPLOY_REF=production`), and `test`, the default, which runs the whole test suite
first (about 20 minutes): how this server worked before the GitHub pipeline, kept for a server
without one. `SLOP_DEPLOY_DESKTOP` lists the desktop apps a deploy builds afterwards: `linux`
by default, `linux windows` here.

## The desktop app

There are two apps, and they install side by side:

| | **SLAPorSLOP** | **Slop Dev** |
|---|---|---|
| Talks to and updates from | slaporslop.games | this test server |
| Product name (installers, packages), window title | `Slop`, SLAPorSLOP | `Slop Dev`, SLAPorSLOP Dev |
| Identifier, program | `dev.ironpoint.slop`, `slop-desktop` | `dev.ironpoint.slopdev`, `slop-dev` |
| Windows installer | built on GitHub's Windows runner by the pipeline, uploaded once the owner approved | cross-compiled here after each deploy that changed the app |
| Linux `.deb`, `.rpm` | built on the production server after each deploy that changed the app | built here after each deploy that changed the app |
| Releases without maker signatures | refused | accepted (private test repositories can't make attestations, docs/TESTING.md) |

Every build sets up `crates/slop-desktop/tauri.conf.json` with `deploy/desktop-config.js` just
before `tauri build`: the version (`0.1.<number of commits>`, shared by all platforms), the site,
and, for a test site (`*.sslip.io`, `localhost`), the **Slop Dev** name, window title, identifier
and program name. The identifier keeps the two apart: each has its own settings, library and
chat folders, its own sign-in and chat keys in the system keychain (named after the identifier),
its own single-instance lock and its own entry in Programs and Features or the package manager.
Sign-in opens the browser and polls the site, so there's no link scheme to share.

The product names stay `Slop` and `Slop Dev` after the rename to SLAPorSLOP (2026-10-27), on
purpose: Tauri's Windows installer names the install folder (`%LOCALAPPDATA%\Slop`), the
Programs and Features entry, the registry key that remembers where it's installed and the Start
menu shortcut after the product name, and the Linux packages are named after it. A new product
name would make the next update install a second copy beside the old one instead of updating it.
The windows, the tray and the app's own text say SLAPorSLOP; the Start menu entry, the
installer's title, Programs and Features and the Linux menu entry still say Slop.

Each server signs its builds for the app's updater with `SLOP_UPDATER_KEY` (only on the servers)
when they're published. The app checks for updates shortly after it starts and every 3 hours, and
shows a notice ("SLAPorSLOP 0.1.N is available: Update and restart / Later"); updates are never
installed without the player choosing to. The website's store page links the newest installers.

**Uploads.** Production takes Windows builds only from `pipeline.yml` on main, from a job in the
`desktop-updates` environment, which only the pipeline's `publish-windows` job uses and which runs
only after the owner approved `production` (`SLOP_DESKTOP_REPO`, `SLOP_DESKTOP_WORKFLOW`,
`SLOP_DESKTOP_REF`, `SLOP_DESKTOP_ENVIRONMENT`; "Production" below), and never an older version
than it has. This server leaves `SLOP_DESKTOP_ENVIRONMENT` unset and so takes no uploads at all:
everything it offers was built here and published with `slop-api desktop publish`.

**Linux packages** (`deploy/desktop-linux/build.sh`) are each built in a container of the oldest
system they support: a `.deb` on Ubuntu 22.04 (for Ubuntu 22.04+ and Debian 12+) and an `.rpm`
on Rocky Linux 10 (for Fedora as it is, and RHEL/Rocky/Alma 10 with EPEL and CRB enabled; EL9
lacks WebKitGTK 4.1, which Tauri 2 needs).

**The Windows installer** (`deploy/desktop-windows/build.sh`) is cross-compiled the way Tauri
documents it ("Build Windows apps on Linux and macOS"): the MSVC target with `cargo-xwin`, LLVM's
`lld` and `llvm-rc`, and NSIS's `makensis`, in `deploy/desktop-windows/Containerfile.windows`
(rootless podman, no capabilities; the container gets the version, the site and the
release-signing public key, never the updater key). Its caches, including Microsoft's CRT and
Windows SDK files that `cargo-xwin` downloads on first use (accepting Microsoft's licence for
them, https://go.microsoft.com/fwlink/?LinkId=2086102), are in the `slop-build-cache-windows`
volume. The first build takes about 7 minutes (the image, the SDK download and every crate),
later ones about 2. Tauri calls cross-compiling experimental, so production's app is still built
on a real Windows machine.
Neither installer is Authenticode-signed yet, so Windows SmartScreen warns on first install.

## Day to day

```sh
journalctl --user -u slop-deploy -f          # watch deploys
journalctl --user -u slop-api -f             # the API's log
journalctl --user -u 'slop-desktop-*' -f     # the desktop builds
systemctl --user start slop-deploy           # deploy now instead of waiting
rm ~/slop-deploy/builds/failed-*             # retry a commit that failed
deploy/promote.sh                            # send dev to production (asks; then approve on GitHub)
```

Reviewing and moderating is done in the website's **Admin** panel (accounts with admin rights).
Give an account admin rights from the server, after it has signed in once:

```sh
set -a; . ~/.config/slop/slop.env; set +a
~/slop-deploy/current/slop-api admin grant <account ID> --reviewer <you>   # the ID from their profile link
```

The same staff commands also work from the server:

```sh
set -a; . ~/.config/slop/slop.env; set +a
~/slop-deploy/current/slop-api review pending
```

## Production (slaporslop.games)

Production runs at **https://slaporslop.games** on its own server (Fedora, user `slop`, rootless
podman), laid out like this one: `~/slop-deploy`, `~/.config/slop/slop.env`, the user units from
`deploy/systemd`, Postgres in `slop-pg` on `127.0.0.1:5433`, the API on `127.0.0.1:8090`.

**What it deploys.** Only the commit the `production` tag points to, which the pipeline moves
when the owner approves a run ("How changes ship", above). Within two minutes production's
`update.sh` fetches the tag, refuses a commit that isn't on `main` or isn't signed (as here),
builds it without the tests (they passed on GitHub, and production has no test database),
snapshots the database, switches, and rolls back if it isn't healthy. Its Linux packages are
built afterwards on that server.

**The deploy's settings.** Production picks its mode in a drop-in
(`systemctl --user edit slop-deploy.service`), with the read-only deploy key ("A read-only deploy
key", below):

```ini
[Service]
Environment=SLOP_DEPLOY_REF=production
Environment=SLOP_DEPLOY_MODE=production
Environment=SLOP_DEPLOY_REMOTE=git@github-slop-deploy:DocFoxHound/slop.git
```

**The desktop app's settings**, in production's `slop.env`: Windows builds only from approved
pipeline runs on main ("The desktop app", above).

```sh
SLOP_PUBLIC_URL=https://slaporslop.games
SLOP_FORMER_URLS=https://slopai.games
SLOP_DESKTOP_REPO=DocFoxHound/slop
SLOP_DESKTOP_REF=refs/heads/main
SLOP_DESKTOP_WORKFLOW=pipeline.yml
SLOP_DESKTOP_ENVIRONMENT=desktop-updates
SLOP_DESKTOP_DIR=/home/slop/slop-desktop
```

Both apps trust the same keys, so production uses this server's `SLOP_UPDATER_KEY` and
`SLOP_SIGNING_KEY`, and the same `~/.config/slop/desktop-build.env`. Production's app never accepts
releases without a maker signature; only test sites' do (`crates/slop-desktop/build.rs`).

**Caddy.** `deploy/slop-prod.caddyfile` serves `slaporslop.games`, sends `www.slaporslop.games` there,
keeps serving the API on the former address `slopai.games` (installed desktop apps, makers' build
workflows and webhooks still call it; its pages redirect; keep the domain registered for good, and
`SLOP_FORMER_URLS` lists it so build tokens naming it are accepted), and
has the browser demos' `play.slaporslop.games` commented out until it has a DNS record and
`SLOP_PLAY_URL` ("Browser demos", below). Copy it to `/etc/caddy/Caddyfile.d/` there and reload.

## GitHub App

SLAPorSLOP's GitHub App lets GitHub tell SLAPorSLOP when a maker publishes a release (a webhook), and gives
requests about each repository that has it installed their own API allowance. Without it SLAPorSLOP
polls on the shared `GITHUB_TOKEN`, which runs out at around 800 watched apps.

1. On GitHub: **Settings → Developer settings → GitHub Apps → New GitHub App**.
   - **Homepage URL:** the site, e.g. `https://slop.example`.
   - **Webhook URL:** `https://slop.example/v1/github/webhook`, **Active**. **Webhook secret:** a
     long random string (`openssl rand -hex 32`).
   - **Repository permissions:** Contents **Read-only**, Metadata **Read-only**. Only if you want
     results on GitHub ("Results on GitHub" below): Commit statuses **Read and write**, the one
     thing the App can ever write.
   - **Organization permissions** (for official teams, `teams.rs`): Members **Read-only**, and
     Administration **Read-only** (to see whether the organization requires 2FA). Nothing else.
   - **Subscribe to events:** **Release**. (Installation events are always sent.)
   - **Where can this GitHub App be installed?** **Any account**, so makers can install it.
2. After creating it, note the **App ID** and the App's public name (in its public link,
   `github.com/apps/<name>`). Under **Private keys**, generate one; a `.pem` file downloads.
3. On the server: put the `.pem` at `~/.config/slop/github-app.pem` (`chmod 600`), and add to
   `slop.env`:

   ```sh
   GITHUB_APP_ID=123456
   GITHUB_APP_SLUG=<name>
   GITHUB_APP_PRIVATE_KEY_FILE=/home/brian/.config/slop/github-app.pem
   GITHUB_APP_WEBHOOK_SECRET=<the secret>
   ```

   then `systemctl --user restart slop-api`. GitHub's **Advanced** tab on the App shows each
   webhook delivery and SLAPorSLOP's answer (204 means handled).

Makers see an **Install on GitHub** link in their app's **Updates** box once it's configured.

### Results on GitHub (optional)

Makers can have SLAPorSLOP put each release's result on its commit on GitHub (a commit status
named SLAPorSLOP). It's off until you do all of this, in this order:

1. On GitHub: **Settings → Developer settings → GitHub Apps →** SLAPorSLOP's App **→ Permissions &
   events → Repository permissions → Commit statuses: Read and write → Save changes**. Do this
   first: with the server switched on before the App asks for the permission, makers would be
   told to accept a request that doesn't exist.
2. What makers who already installed the App see: GitHub emails them that the App asks for a new
   permission, and shows **Review request** on the App's page in their GitHub settings. Until
   they accept, everything they have today keeps working (webhooks, the repository's own API
   allowance); only results on GitHub wait. New installs see "Read and write access to commit
   statuses" on GitHub's install page.
3. Wait until the Privacy Policy version that names Results on GitHub is in effect, which is 15
   days after it is published. Set the variable below only then.
4. On the server, add to `slop.env`:

       SLOP_GITHUB_STATUSES=1

   then `systemctl --user restart slop-api`.
5. Check: the admin page shows no alert about results on GitHub. On an app of yours whose
   repository has the App installed, **Manage** now has **Results on GitHub**: switch it on, send a
   release, and the commit on GitHub shows a SLAPorSLOP status (first "SLAPorSLOP is checking this
   release") within a minute, linking to the app's page.
6. What makers see from now on: the **Results on GitHub** panel on Manage, for public apps on
   GitHub. Nothing is posted for an app until its maker switches it on, and never for private
   apps. Nothing is posted for apps outside the store or after the maker switches it off, with
   one exception: a "Passed" status is corrected if SLAPorSLOP later withdraws that release.

To switch it off: remove the line and restart. The panel disappears and nothing more is posted;
statuses already on GitHub stay (GitHub keeps them). Each maker's choice is kept for when you
switch it back on.

## People payments (Stripe Connect)

Until Stripe keys are set, People works (profiles, portfolios, requests and offers) but nobody can
be paid, so nobody can be hired; pages say "Payments aren't switched on yet". The sandbox
simulates payments instead.

Do this once in a Stripe **sandbox** (test keys, no real money) and again on the **live**
account at launch. Stripe calls webhooks "event destinations"; the steps are the same for both.

1. In Stripe: **Connect → Get started**. SLAPorSLOP is a platform whose sellers (makers, creatives) are
   paid directly and sign up through Stripe's own onboarding; give them the **full Stripe
   dashboard**, and **Stripe** covers losses (refunds, disputes). SLAPorSLOP creates the accounts the
   v1 way (`v1/accounts` with `controller`), so the Accounts v2 notes don't apply.
2. **Developers → Webhooks → Add destination**, scope **Connected accounts**, payload style
   **Snapshot**, the default API version (SLAPorSLOP reads both the older and newer shapes), type
   **Webhook endpoint**, URL `https://<site>/v1/stripe/webhook`. Events:
   `checkout.session.completed`, `checkout.session.async_payment_succeeded`,
   `checkout.session.expired`, `charge.refunded`, `charge.dispute.created`, `account.updated`,
   `invoice.paid`, `customer.subscription.deleted`.
3. A **second destination** at the same URL, scope **Your account** (fix bounties' saved cards),
   Snapshot, the same API version. Events: `checkout.session.completed`, `charge.refunded`,
   `charge.dispute.created`, `checkout.session.expired`.
4. Add to `~/.config/slop/slop.env` and restart. The secret key is under **Developers → API
   keys** (the publishable `pk_` key isn't used). Each destination has its own **signing secret**
   (on its page, **Reveal**); list both, comma-separated. Type them into the file yourself: never
   paste them into a chat or a ticket.
   ```
   STRIPE_SECRET_KEY=sk_test_…   # sk_live_… only after the lawyer's review (LEGAL §4)
   STRIPE_WEBHOOK_SECRET=whsec_connected…,whsec_platform…
   ```
   Check: an app's `GET /v1/apps/{slug}/donate` no longer says donations aren't switched on.
5. Before live keys: DAC7 and HMRC platform-reporting registration (LEGAL-GUIDANCE §16 checklist).
6. Once SLAPorSLOP has its EU OSS / UK VAT registrations, put the numbers in `SLOP_VAT_ID` so fee
   statements show them (e.g. `SLOP_VAT_ID=EU372000000 · GB000000000`).

## Contact address

The website's Contact page (`/contact`, the Terms' "contact page on SLAPorSLOP") publishes one address
for legal notices, authorities, copyright claims, security problems and everything else:
```
SLOP_CONTACT_EMAIL=slop@example.com
```
`/.well-known/security.txt` uses it too, unless `SLOP_SECURITY_CONTACT` names a different contact.

## Email (notifications)

Until SMTP is set, notifications only show under the 🔔 in SLAPorSLOP. To email them too (each user
chooses which kinds on their account page), add to `~/.config/slop/slop.env` and restart:
```
SLOP_SMTP_URL=smtps://user:password@smtp.example.com:465
SLOP_EMAIL_FROM=SLAPorSLOP <notifications@your-domain>
```
Use a provider with a data processing agreement (PRIV-5), and set SPF/DKIM for the From domain.

## More sign-ins (Google, GitLab, Bitbucket, Microsoft, Discord)

Each turns on once its app keys are in `~/.config/slop/slop.env`:

| Provider | Create the app | Callback URL | Scopes |
|---|---|---|---|
| Google | Google Cloud Console → APIs & Services → Credentials → OAuth client (Web) | `https://<site>/v1/auth/google/callback` | openid, email, profile |
| GitLab | gitlab.com → Preferences → Applications | `https://<site>/v1/auth/gitlab/callback` | read_user |
| Bitbucket | Workspace settings → OAuth consumers | `https://<site>/v1/auth/bitbucket/callback` | Account: Read, Email |
| Microsoft | portal.azure.com → App registrations → New registration ("Accounts in any organizational directory and personal Microsoft accounts"; platform Web), then Certificates & secrets → New client secret | `https://<site>/v1/auth/microsoft/callback` | openid, profile, email (asked at sign-in) |
| Discord | discord.com/developers/applications → New Application → OAuth2 (Client ID, Reset Secret, add the redirect) | `https://<site>/v1/auth/discord/callback` | identify, email (asked at sign-in) |

Then `GOOGLE_CLIENT_ID`/`GOOGLE_CLIENT_SECRET` (and likewise `GITLAB_…`, `BITBUCKET_…`, `MICROSOFT_…`,
`DISCORD_…`) and restart
the API. The API also needs `git` installed: it reads repositories on other hosts for ownership
codes (repo_owner.rs).

## Phone notifications (web push)

Phones and browsers get notifications through web push once the server has a VAPID key:
```
slop-api keys generate-vapid          # prints SLOP_VAPID_PRIVATE_KEY=…
SLOP_VAPID_PRIVATE_KEY=…              # in ~/.config/slop/slop.env (and the sandbox's env)
SLOP_VAPID_SUBJECT=https://your-domain   # or mailto:; push services contact it about abuse
```
Changing the key means everyone switches phone notifications on again.

## Release scanner

`SLOP_SCANNER=local` scans every release file before review (DESIGN §10, SECURITY §5.2). The API
runs `SLOP_SCAN_COMMAND` (here `~/slop-deploy/bin/slop-scan`), which starts the `slop-scanner`
container (`deploy/scanner`: ClamAV, YARA with YARA-Forge's rules, capa) for one file:
no network, read-only, no capabilities, 4 GB of memory, 25 minutes, and the file on stdin to an
unprivileged user inside (an unmapped ID outside, not this account). Nothing in the file is ever
run. A file the scanner couldn't scan completely (an archive that won't unpack or is past the
limits, an engine error or timeout) is held for a person, like one it flags. Every six hours the
API also runs `slop-scan --match-hashes` to check the fingerprints of live releases' programs
against the newest ClamAV signatures (rescan.rs); full weekly re-scans are off unless
`SLOP_RESCAN_EVERY_DAYS` is set. Releases from GitHub are mostly scanned on the maker's own runner
(Slop Build, Slop Check), with the image `.github/workflows/scanner.yml` publishes at
`ghcr.io/docfoxhound/slop-scanner` (make that package public once, under the repository's
Packages); a release waiting for its scan from GitHub is scanned here after
`SLOP_CI_SCAN_WAIT_MINUTES` (30) if none comes. `slop-scan-update` (the timer) refreshes ClamAV's signatures
and, when YARA-Forge has a new release, builds the rules that hold a file and the ones that make
a note (`rules.py`, leaving out rules without a licence SLAPorSLOP can use).

```sh
podman build --ignorefile deploy/scanner/Containerfile.dockerignore -t slop-scanner -f deploy/scanner/Containerfile .
podman volume create slop-scan-db
podman run --rm --user 0 -v slop-scan-db:/db --entrypoint sh slop-scanner -c 'chown -R 900 /db'
podman run --rm -v slop-scan-db:/db --entrypoint slop-scan-update slop-scanner   # first signatures
install -m 755 deploy/scanner/slop-scan ~/slop-deploy/bin/slop-scan
systemctl --user enable --now slop-scan-update.timer
# in slop.env: SLOP_SCANNER=local and SLOP_SCAN_COMMAND=/home/brian/slop-deploy/bin/slop-scan
```

The deploy (`deploy/update.sh`) rebuilds the image, replaces `~/slop-deploy/bin/slop-scan` and
refreshes the signatures when `deploy/scanner` changes, wherever that command is installed; build it
by hand only the first time. Windows builds also need Microsoft Defender's
check, which arrives from Slop Build or Slop Check on GitHub's Windows runners
(`/v1/slop-build/checks`); with the scanner on, a Windows file can't be approved without a clean
one unless a reviewer clears it.

## Scanning server

Production scans nothing itself (owner decision 2026-11-18): the test server, which has more
room, is also SLAPorSLOP's scanning server, so nothing a maker sent is opened on the machine with
the website and the database. It runs as its own account, `slopscan`, which holds nothing but
the scanner: not the repository's working copies, the test database or anyone's keys.

- **What it does:** `slop-api scan-server` (scan_server.rs, `slop-scan-server.service`) takes a
  file from production, runs `slop-scan` on it exactly as a local scanner would, gives back the
  report and deletes the file. Fingerprint checks (`--match-hashes`) and source checks
  (`--source`, a repository's archive) go the same way. Three scans run at once
  (`SLOP_SCAN_JOBS`), the rest wait their turn.
- **Who can reach it:** Caddy (`deploy/slop-scan.caddyfile`) lets only production's address in,
  and the server also wants production's token (`SLOP_SCAN_TOKEN`, in
  `~/.config/slop/scan-server.env` there and in production's `slop.env`).
- **Keeping it current:** its `slop-deploy.timer` runs `update.sh` in its `scanner` mode: the
  commit the `production` tag names, the program only, and the scanner image when it changed.
- **When it's down:** releases wait and are tried again every five minutes, without using up
  their tries; a maker's re-run of the scans is given back. Admins get an alert after an hour.

Setting it up, once, after a promotion that includes it (the setup script refuses before):

```sh
# as an admin of the test server
sudo useradd --create-home --comment "SLAPorSLOP scanning server" slopscan
sudo loginctl enable-linger slopscan
sudo install -o slopscan -m 755 deploy/scan-server-setup.sh ~slopscan/
sudo cp deploy/slop-scan.caddyfile /etc/caddy/Caddyfile.d/
sudo systemctl reload caddy
sudo -iu slopscan env XDG_RUNTIME_DIR=/run/user/$(id -u slopscan) bash scan-server-setup.sh
```

The script prints the token once. Then in production's `slop.env`: `SLOP_SCANNER=remote`,
`SLOP_SCAN_URL=https://scan.188-68-41-241.sslip.io/` and `SLOP_SCAN_TOKEN=` that token, and
restart `slop-api` there. Production then no longer needs its own scanner: `systemctl --user
disable --now slop-scan-update.timer` and `rm ~/slop-deploy/bin/slop-scan` (which also stops the
deploy rebuilding the image), and `podman image rm slop-scanner` and `podman volume rm slop-scan-db`.

## Backups

`deploy/backup/slop-backup.sh` (installed as `~/slop-deploy/bin/slop-backup`) dumps `slop_prod`
with `pg_dump --format=custom`, checks the dump lists, and copies the roles and `~/.config/slop`
(the env files, so the signing keys) beside it. 14 daily and 8 weekly copies stay in
`~/slop-backups` (mode 700). `slop-restore-check` restores the newest into `slop_restore_check`
every Sunday, compares row counts with the live database, and drops it.

To restore for real:

```sh
podman exec slop-pg createdb -U slop slop_restored
podman exec -i slop-pg pg_restore -U slop --no-owner --role=slop_prod -d slop_restored < ~/slop-backups/daily/slop_prod-<time>.dump
# check it, stop slop-api, rename the databases, start slop-api
```

**These copies are on the same disk.** They cover mistakes, not losing the machine. Set
`SLOP_BACKUP_OFFSITE` in the backup service's environment to a command that copies its
arguments somewhere else (for example `rclone copy --` to Backblaze B2 or Cloudflare R2, whose
free tiers fit).

**Encrypt them to a key that isn't on this machine.** On your own computer:
`gpg --quick-generate-key "Slop backups" ed25519 encrypt never`, then
`gpg --armor --export "Slop backups" > slop-backups.pub` and keep the private key (and a copy of
it) somewhere safe off this server. Here: `gpg --import slop-backups.pub` and set
`SLOP_BACKUP_GPG_RECIPIENT=<its fingerprint>` in the backup service's environment
(`systemctl --user edit slop-backup.service`, `[Service]` `Environment=…`). From then on the
settings-and-keys archive is only stored encrypted (`config-*.tar.gz.gpg`), and everything sent
off-site is encrypted. The local database dumps stay readable for the weekly restore check.
Restore the keys with `gpg --decrypt config-<time>.tar.gz.gpg | tar -xz` on a machine that has
the private key.

## Staff and approvals

`slop-api admin grant <who>` makes someone staff with the owner role; the Admin → Staff tab gives
and takes the other roles. `SLOP_APPROVALS_REQUIRED` in `slop.env` is how many different staff
approve a sensitive action (withdrawing a release, delisting, suspending, changing roles). It's 1
while there's one person; set it to 2 and restart once there's a second.

## Alerts

The API checks every five minutes (`ops.rs`) and tells every admin under the 🔔, by phone push,
and by email once SMTP is set: a missing or stale backup or restore check
(`SLOP_OPS_BACKUP_DIR=/home/brian/slop-backups`), a commit that failed to build or deploy
(`SLOP_OPS_DEPLOY_DIR=/home/brian/slop-deploy`), a nearly full disk, the scanner failing,
urgent and serious reports as they arrive and any report past its deadline, releases waiting
over a day, revocations, admin changes, and payments not matching Stripe. The admin queue lists
what's still open.

If the whole server is down, nothing on it can say so: point a free outside uptime check
(UptimeRobot, Healthchecks.io, Better Stack) at `https://<site>/healthz`.

## Encrypted fields

`SLOP_FIELD_KEY` (32 random bytes, base64) encrypts personal fields at rest, VAT numbers today.
Keep it with the other keys: without it they can't be read. It's set in `slop.env` and the
sandbox has its own.

## Private repositories outside GitHub

Makers' read-only tokens for private GitLab, Bitbucket and Gitea/Forgejo repositories
(`repo_tokens.rs`) are encrypted with `SLOP_REPO_TOKEN_KEY` in `slop.env` (32 random bytes,
base64: `openssl rand -base64 32`). Keep it with the other keys: losing or changing it makes
every saved token unreadable, and makers have to save theirs again. Unset, makers can't save
tokens. The sandbox has its own key.

The source check reads repositories on GitHub and on the hosts in `SLOP_SOURCE_HOSTS`
(default `gitlab.com=gitlab,codeberg.org=gitea`). Add a self-hosted GitLab or Gitea/Forgejo
server as `host=gitlab` or `host=gitea` to read its public repositories too.

## Database roles

The API runs as a database role that doesn't own the tables (migration 0050, SECURITY §9). It
reads and writes as usual, but only adds rows to payments, vote history and the staff audit log,
and can't switch off their append-only triggers; only the owner can. Migrations run as the owner
in their own step (`slop-api migrate`, `slop-migrate.service`), whose env file is the only place
the owner's password lives, so code running in the API can't reach it. Until this is set up, the
API runs migrations itself and logs "the API owns its tables" at start.

1. `deploy/db-roles.sh postgres://<owner>:<password>@<host>:<port>/<database>` (the current
   `DATABASE_URL`). It creates the role `slop_app` with a new password and prints two lines.
2. Put `SLOP_MIGRATE_DATABASE_URL=…` (the owner) in a new `~/.config/slop/slop-migrate.env`
   (mode 600). In `~/.config/slop/slop.env`, set the new `DATABASE_URL`, add
   `SLOP_MIGRATIONS=external`, and remove any `SLOP_MIGRATE_DATABASE_URL`.
3. Install the units: copy `deploy/systemd/slop-migrate.service` and `slop-api.service` to
   `~/.config/systemd/user/`, then `systemctl --user daemon-reload && systemctl --user restart slop-api`.
   Check the warning is gone: `journalctl --user -u slop-api -n 20`.

The simulation sandbox (`slop_sim`) wipes its own ledgers, so it keeps the owner's URL.

## The build container

`update.sh` never runs a commit's code on the server itself. The release build and the website
build (and in test mode the tests, lints and browser tests) run in `deploy/build/Containerfile` (rootless podman, as the
deploying user but with no capabilities), which sees only the deploy clone, a cache folder
(`~/slop-deploy/cache`) and an output folder (`~/slop-deploy/out`, with each step's log). It has
the host's network so it can fetch crates and reach the test database on `127.0.0.1:5434`, but no
home folder, secrets or keys. The image is rebuilt when the Containerfile changes. GitHub's
pipeline runs the same image and script for its checks. A commit's code still runs with the
API's rights once it's deployed: that's what branch protection and signed commits are for. The
desktop builds work the same way, each in its own container ("The desktop app").

## Signed commits

Once `~/slop-deploy/allowed_signers` exists, `update.sh` deploys only commits signed by a key in
it (SSH signing; the file is in `ssh-keygen`'s allowed-signers format, one
`<email> <public key>` per line). Unsigned or wrongly signed commits are skipped and logged.

1. Sign your commits: `git config --global gpg.format ssh`,
   `git config --global user.signingkey ~/.ssh/id_ed25519.pub`, `git config --global commit.gpgsign true`.
   Add the same key on GitHub as a *signing* key.
2. `echo "86894115+DocFoxHound@users.noreply.github.com $(cat ~/.ssh/id_ed25519.pub)" > ~/slop-deploy/allowed_signers`.
3. Push a signed commit and watch it deploy (`journalctl --user -u slop-deploy -f`).

## A read-only deploy key

The deploy fetches from GitHub over SSH. Give it its own key that can only read:

1. `ssh-keygen -t ed25519 -N "" -f ~/.ssh/slop_deploy -C slop-deploy`
2. On GitHub: the repository's Settings → Deploy keys → Add, paste `~/.ssh/slop_deploy.pub`,
   leave "Allow write access" off.
3. Add to `~/.ssh/config`:
   ```
   Host github-slop-deploy
     HostName github.com
     User git
     IdentityFile ~/.ssh/slop_deploy
     IdentitiesOnly yes
   ```
4. `git -C ~/slop-deploy/repo remote set-url origin git@github-slop-deploy:DocFoxHound/slop.git`
   and set `Environment=SLOP_DEPLOY_REMOTE=git@github-slop-deploy:DocFoxHound/slop.git` in
   `slop-deploy.service`.

## Rolling back

Before switching to a new build, `update.sh` dumps the production database to
`~/slop-deploy/predeploy/` (the last three are kept). If a build's migration went wrong, after
switching `current` back:

```
podman exec slop-pg createdb -U slop slop_prod_restored
podman exec -i slop-pg pg_restore -U slop --no-owner --role=slop_prod -d slop_prod_restored < ~/slop-deploy/predeploy/<file>.dump
```

then swap the databases' names while the API is stopped. Migrations should also stay compatible
with the release before them (add columns and tables; remove in a later release), so going back
a build rarely needs this.

## Log retention

SLAPorSLOP's database keeps no IP addresses, Caddy has no access log, and the API doesn't log them.
The system journal holds the services' own logs; keep it to 90 days at most (LEGAL-GUIDANCE §15)
in `/etc/systemd/journald.conf`:

```ini
[Journal]
MaxRetentionSec=90day
```

then `sudo systemctl restart systemd-journald`. Records with legal keeping periods (reports,
decisions, law-enforcement requests, agreement acceptances) are purged by the API itself
(`retention.rs`).

## Browser demos

New games with a web build can be played in the browser for their first 14 days (demos.rs). Off
until set up, and capped so it can't grow into a bill:

1. Copy the updated `deploy/slop.caddyfile` (it adds `play.188-68-41-241.sslip.io`) to
   `/etc/caddy/Caddyfile.d/` and reload Caddy.
2. In `~/.config/slop/slop.env`: `SLOP_PLAY_URL=https://play.188-68-41-241.sslip.io` and
   `SLOP_DEMO_DIR=/home/brian/slop-demos`, then `systemctl --user restart slop-api`.

Limits (optional settings): `SLOP_DEMO_DAYS` (14), `SLOP_DEMO_MAX` demos at once (10) and
`SLOP_DEMO_DAILY_GB` served per day across all demos (20); past the daily cap, players are told
to install the game instead. Demos are deleted when they end.

## Source code link

The server, website and desktop app are under the AGPL (README "License"), which asks a network
service to offer its users the source of the version they use. The website's **Source code** page
(`/source`, from `GET /v1/source`) says the code isn't public yet until `SLOP_SOURCE_URL` is set in
`~/.config/slop/slop.env` to the public repository (`https://…`, no trailing slash). The deploy
builds with `SLOP_COMMIT`, so the page then links the exact commit running.

## The simulated store

The test site holds a made-up store beside its real test data: about 400 apps by "Sim maker"
accounts, 1,500 players with their libraries, votes and reviews, People jobs, reports and
donations (`docs/SIMULATION.md`). It's test data like the rest of the test site's database and
never goes to production: `SLOP_SIMULATION` is refused on any server that isn't a test site
(localhost, `*.sslip.io`), and production's database is its own.

- **Making it:** `deploy/simulated-store.sh [--apps N] [--users N] [--days N] [--seed N]`
  backs the database up, generates the store in a scratch `slop_seed_sim` database (the
  generator wipes where it runs) and copies it in, in one transaction. It refuses a database
  that already has one: to make a new one, restore the backup it took first.
- **On the site** (`SLOP_SIMULATION=true` in `slop.env`): a banner on every page, and for signed-in
  staff, "view as a simulated user" (`/sim`). The repository check skips the simulated apps,
  whose repositories are invented.
- **Live players:** `slop-sim-pulse.service` replaces the simulated players every minute; real
  players' sessions are left alone.

Until 2026-11-30 the simulation had a site of its own, `sim.188-68-41-241.sslip.io`, on a
`slop_sim` database (backed up in `~/slop-backups/before-sim-merge-2026-11-30/`).

## Setting it up again

```sh
cp deploy/systemd/*.service deploy/systemd/*.timer ~/.config/systemd/user/  # incl. slop-desktop-linux@ and -windows@
mkdir -p ~/.config/systemd/user/slop-deploy.service.d   # the test server only; production has its own drop-in
cp deploy/systemd/slop-deploy-test-server.conf ~/.config/systemd/user/slop-deploy.service.d/test-server.conf
systemctl --user daemon-reload
install -m 755 deploy/update.sh ~/slop-deploy/bin/update.sh
cp deploy/slop.caddyfile /etc/caddy/Caddyfile.d/ && caddy reload --config /etc/caddy/Caddyfile --adapter caddyfile
systemctl --user enable --now slop-api.service slop-deploy.timer
# The release scanner: see "Release scanner" above
# Optional: the simulated store beside the test data (see "The simulated store")
deploy/simulated-store.sh && echo SLOP_SIMULATION=true >> ~/.config/slop/slop.env
systemctl --user restart slop-api.service && systemctl --user enable --now slop-sim-pulse.service
```

plus `~/.config/slop/slop.env` (see `.env.example`; make keys with `slop-api keys generate` and
`slop-api keys generate-updater`, and put the updater's public key in
`crates/slop-desktop/tauri.conf.json`).
