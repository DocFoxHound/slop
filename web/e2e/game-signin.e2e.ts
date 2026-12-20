// SPDX-License-Identifier: AGPL-3.0-or-later
// Sign in with SLAPorSLOP for games (crates/slop-api/src/game_signin.rs): the maker turns it on
// from Manage, the player says yes once before Play, the game's server (played by the test) swaps
// codes, the account page takes the yes back, and the browser's flow comes straight back or asks.
import { createHash, randomBytes } from "node:crypto";
import AxeBuilder from "@axe-core/playwright";
import type { Page } from "@playwright/test";

import { MAKER, MAKER_NAME, newApp, ok } from "./admin-helpers";
import { asDesktop } from "./desktop-helpers";
import { expect, server, signIn, test } from "./fixtures";

const TAGS = ["wcag2a", "wcag2aa", "wcag21aa", "wcag22aa"];

/** The game's server swapping a code. */
async function swap(clientId: string, secret: string, form: Record<string, string>) {
  return fetch(`${server.url}/v1/game-signin/token`, {
    method: "POST",
    headers: {
      "Content-Type": "application/x-www-form-urlencoded",
      Authorization: `Basic ${Buffer.from(`${clientId}:${secret}`).toString("base64")}`,
    },
    body: new URLSearchParams({ grant_type: "authorization_code", ...form }),
  });
}

/** The game's own listener on this computer: records where the browser came back to. */
async function listen(page: Page, prefix: string): Promise<() => URL | undefined> {
  let seen: URL | undefined;
  await page.route(`${prefix}/**`, async (route) => {
    seen = new URL(route.request().url());
    await route.fulfill({ status: 200, contentType: "text/html", body: "<title>Game</title><p>Signed in.</p>" });
  });
  return () => seen;
}

function authorizeUrl(clientId: string, redirect: string, extra: Record<string, string> = {}) {
  const verifier = randomBytes(32).toString("base64url");
  const q = new URLSearchParams({
    response_type: "code",
    client_id: clientId,
    redirect_uri: redirect,
    code_challenge: createHash("sha256").update(verifier).digest("base64url"),
    code_challenge_method: "S256",
    state: "game-state",
    scope: "openid profile",
    ...extra,
  });
  return { url: `/v1/game-signin/authorize?${q}`, verifier };
}

test("a game signs its player in: turned on in Manage, asked once at Play, taken back on the account page", async ({ page }) => {
  const slug = `signin-${Date.now().toString(36)}`;
  await newApp({ slug, title: "Signin Quest" });
  await signIn(page, MAKER);

  // The maker turns it on: the secret is shown once, with the client ID and issuer.
  await page.goto(`/publish/${slug}/manage`);
  const panel = page.getByRole("region", { name: "Sign in with SLAPorSLOP" });
  await panel.getByRole("button", { name: "Turn on" }).click();
  await expect(panel.getByText(/it isn't shown again/)).toBeVisible();
  const codes = panel.locator("code");
  const clientId = (await codes.nth(0).textContent()) ?? "";
  const secret = (await codes.nth(1).textContent()) ?? "";
  expect(clientId).toMatch(/^slopgame_/);
  expect(secret).toMatch(/^slopgs_/);
  await expect(codes.nth(2)).toHaveText(`${server.url}/v1/game-signin`);
  const port = 47_000 + Math.floor(Math.random() * 1000);
  const redirect = `http://127.0.0.1:${port}/signed-in`;
  await panel.getByRole("textbox", { name: /Return addresses/ }).fill(redirect);
  await panel.getByRole("button", { name: "Save addresses" }).click();
  await expect(panel.getByText("Saved.")).toBeVisible();
  const manage = await new AxeBuilder({ page }).include(".game-signin-panel").withTags(TAGS).analyze();
  expect(manage.violations).toEqual([]);

  // Play in the SLAPorSLOP app asks first; the answer starts the game.
  await asDesktop(page, { state: "none" }, { installed: [{ slug, title: "Signin Quest" }] });
  await page.goto(`/app/${slug}`);
  const box = page.locator(".install-box");
  await box.getByRole("button", { name: "▶ Play" }).click();
  const ask = box.getByRole("dialog", { name: "Sign in to Signin Quest" });
  await expect(ask).toContainText(`as ${MAKER_NAME}`);
  await expect(ask).toContainText("Never your email");
  const asked = await new AxeBuilder({ page }).include(".install-box").withTags(TAGS).analyze();
  expect(asked.violations).toEqual([]);
  await ask.getByRole("button", { name: "Sign me in and play" }).click();
  await expect(ask).toBeHidden();
  await expect
    .poll(() =>
      page.evaluate(() =>
        (window as unknown as { __desktopCalls: Array<{ cmd: string }> }).__desktopCalls.filter((c) => c.cmd === "launch_app").length,
      ),
    )
    .toBe(1);
  // Not asked again.
  await box.getByRole("button", { name: "▶ Play" }).click();
  await expect(box.getByRole("dialog", { name: "Sign in to Signin Quest" })).toBeHidden();

  // A launch carries a code, which the game's server swaps for the player.
  const launched = (await ok(MAKER, "POST", `/v1/apps/${slug}/launch?platform=windows`)) as { signin_code: string };
  const res = await swap(clientId, secret, { code: launched.signin_code });
  expect(res.status).toBe(200);
  const player = ((await res.json()) as { player: { id: string; name: string } }).player;
  expect(player.name).toBe(MAKER_NAME);

  // The browser's flow: said yes already, so straight back with a code (read from the redirect
  // with this browser's cookies: a redirect straight to a made-up local address can't be caught).
  const quick = authorizeUrl(clientId, redirect);
  const straight = await page.request.get(quick.url, { maxRedirects: 0 });
  expect(straight.status()).toBe(303);
  const back = new URL(straight.headers()["location"]);
  expect(`${back.origin}${back.pathname}`).toBe(redirect);
  expect(back.searchParams.get("state")).toBe("game-state");
  const again = await swap(clientId, secret, { code: back.searchParams.get("code")!, code_verifier: quick.verifier, redirect_uri: redirect });
  expect(again.status).toBe(200);
  expect(((await again.json()) as { player: { id: string } }).player.id).toBe(player.id);

  // Asked again on purpose: the page names the game, its maker and where the answer goes.
  const seen = await listen(page, `http://127.0.0.1:${port}`);
  const consent = authorizeUrl(clientId, redirect, { prompt: "consent" });
  await page.goto(consent.url);
  await expect(page).toHaveURL(new RegExp(`^${server.url}/game-signin/[0-9a-f-]+$`));
  const form = page.getByRole("region", { name: "Sign in to Signin Quest?" });
  await expect(form).toContainText(`by ${MAKER_NAME}`);
  await expect(form).toContainText("on this computer");
  const signinPage = await new AxeBuilder({ page }).include(".connect-ai").withTags(TAGS).analyze();
  expect(signinPage.violations).toEqual([]);
  await form.getByRole("button", { name: "No" }).click();
  await expect.poll(() => seen()?.searchParams.get("error")).toBe("access_denied");

  // The account page lists it; Allow gives the yes back, Stop takes it away.
  await page.goto("/account#game-signins");
  const list = page.getByRole("region", { name: "Games you sign in to" });
  await expect(list).toContainText("you said no");
  await list.getByRole("button", { name: "Let Signin Quest sign you in" }).click();
  await list.getByRole("button", { name: "Stop Signin Quest signing you in" }).click();
  await expect(list.getByRole("button", { name: "Let Signin Quest sign you in" })).toBeVisible();
  const stopped = (await ok(MAKER, "POST", `/v1/apps/${slug}/launch?platform=windows`)) as { signin_code: string | null };
  expect(stopped.signin_code).toBeNull();
});

test("a game or return address SLAPorSLOP doesn't know gets nothing back", async ({ page }) => {
  await page.goto(`/v1/game-signin/authorize?client_id=slopgame_nobody&response_type=code&redirect_uri=${encodeURIComponent("https://evil.example/cb")}`);
  await expect(page).toHaveURL(`${server.url}/game-signin?problem=client`);
  await expect(page.getByRole("heading", { name: "SLAPorSLOP doesn't know this game" })).toBeVisible();
});
