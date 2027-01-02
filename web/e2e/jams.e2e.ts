// SPDX-License-Identifier: AGPL-3.0-or-later
// Bringing people in: a jam from staff making it to a maker's entry on its page (jams.rs), the
// links SLAPorSLOP hands out counting their visits (campaigns.rs), and what a shared link and a
// rating badge show (share.rs). The jam is deleted after, and the app leaves the store.
import AxeBuilder from "@axe-core/playwright";
import type { Page } from "@playwright/test";

import { closePages, MAKER, newPage, ok, tag } from "./admin-helpers";
import { expect, openFold, server, signIn, test } from "./fixtures";
import { delist, draftApp, list } from "./store-helpers";

const t = tag();
const jam = `jam-${t}`;
const app = `jam-app-${t}`;
const link = `post-${t}`;

test.afterEach(closePages);
test.afterAll(async () => {
  const { jams } = await ok("admin", "GET", "/v1/admin/jams");
  if (jams.some((j: { slug: string }) => j.slug === jam)) await ok("admin", "DELETE", `/v1/admin/jams/${jam}`);
  const { campaigns } = await ok("admin", "GET", "/v1/admin/campaigns");
  if (campaigns.some((c: { tag: string }) => c.tag === link)) await ok("admin", "DELETE", `/v1/admin/campaigns/${link}`);
  await delist(app);
});

async function axe(page: Page) {
  await page.waitForLoadState("networkidle");
  const results = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"]).analyze();
  const serious = results.violations
    .filter((v) => v.impact === "serious" || v.impact === "critical")
    .map((v) => `${v.id}: ${v.help} (${v.nodes.map((n) => n.target.join(" ")).slice(0, 3).join(", ")})`);
  expect(serious, serious.join("\n")).toEqual([]);
}

/** A `datetime-local` value some days from now. */
function inDays(days: number): string {
  const d = new Date(Date.now() + days * 86_400_000);
  return new Date(d.getTime() - d.getTimezoneOffset() * 60_000).toISOString().slice(0, 16);
}

test("staff run a jam, a maker enters it, and players find the entry", async ({ browser, page }) => {
  await draftApp(app, "Jam Pond", { who: MAKER, stage: "coming_soon" });

  // Staff make the jam and publish it.
  const admin = await newPage(browser);
  await signIn(admin, "admin");
  await admin.goto("/admin?tab=store");
  const jams = admin.locator("details").filter({ hasText: "Build-Offs" }).first();
  await jams.getByRole("button", { name: "New Build-Off" }).click();
  const form = jams.getByRole("form", { name: "New Build-Off" });
  await form.getByLabel(/^Address/).fill(jam);
  await form.getByLabel("Name").fill(`Tiny Worlds ${t}`);
  await form.getByLabel(/^Theme/).fill("One screen only");
  await form.getByLabel(/^Starts/).fill(inDays(-1));
  await form.getByLabel(/^Ends/).fill(inDays(6));
  await form.getByLabel(/^Prizes/).fill("$300\n$100");
  await form.getByLabel("Published: everyone can see it").check();
  await axe(admin);
  await form.getByRole("button", { name: "Make the Build-Off" }).click();
  await expect(jams.getByText("0 entries")).toBeVisible();

  // The maker enters a draft from its Overview.
  const maker = await newPage(browser);
  await signIn(maker, MAKER);
  await maker.goto(`/publish/${app}/manage`);
  const panel = maker.getByRole("region", { name: `Build-Off: Tiny Worlds ${t}` });
  await panel.getByRole("button", { name: "Enter this app" }).click();
  await expect(panel).toContainText("This app is entered in the Build-Off. It shows among the entries once it's in the store.");
  await axe(maker);
  await maker.goto(`/publish/${app}/settings`);
  const badge = await openFold(maker, "Rating badge");
  await expect(badge.getByRole("img", { name: "Your badge now" })).toBeVisible();
  await axe(maker);

  // It isn't on the jam's page until it's in the store.
  await page.goto("/");
  await page.getByRole("region", { name: /^Build-Off on now/ }).getByRole("link", { name: `Tiny Worlds ${t}` }).click();
  await expect(page).toHaveURL(new RegExp(`/jams/${jam}$`));
  await expect(page).toHaveTitle(new RegExp(`^Tiny Worlds ${t} · SLAPorSLOP`));
  await expect(page.getByText("No entries in the store yet.")).toBeVisible();
  await expect(page.getByRole("region", { name: "Enter the Build-Off" }).getByRole("link", { name: "Sign in" })).toHaveAttribute(
    "href",
    `/signin?return_to=/jams/${jam}`,
  );
  await list(app, MAKER);
  await page.reload();
  await expect(page.getByRole("region", { name: "Entries" }).getByText("Jam Pond", { exact: true })).toBeVisible();
  await axe(page);
  await page.goto("/jams");
  await expect(page.getByRole("region", { name: "On now" })).toContainText(`Tiny Worlds ${t}`);
  await axe(page);

  // Shared somewhere, the link shows the jam; the badge is a picture anywhere.
  const html = await (await fetch(`${server.url}/jams/${jam}`)).text();
  expect(html).toContain(`<meta property="og:title" content="Tiny Worlds ${t}`);
  const picture = await fetch(`${server.url}/badge/${app}.svg`);
  expect(picture.headers.get("content-type")).toContain("image/svg+xml");
});

test("a link we hand out counts who opened it, and leaves the address clean", async ({ browser, page }) => {
  const admin = await newPage(browser);
  await signIn(admin, "admin");
  await admin.goto("/admin?tab=store");
  const links = admin.locator("details").filter({ hasText: "Links we hand out" }).last();
  await links.getByLabel("What it's for").fill(`Post ${t}`);
  await links.getByLabel(/^Tag/).fill(link);
  await links.getByLabel(/^Page it opens/).fill("/jams");
  await links.getByRole("button", { name: "Make the link" }).click();
  const row = links.getByRole("row").filter({ hasText: `Post ${t}` });
  await expect(row.getByRole("cell").nth(1)).toHaveText("0");

  const counted = page.waitForResponse((r) => r.url().endsWith(`/v1/campaigns/${link}/visit`));
  await page.goto(`/jams?from=${link}`);
  expect((await counted).status()).toBe(204);
  await expect(page).toHaveURL(/\/jams$/);
  await expect(page.getByRole("heading", { name: "Build-Offs", level: 1 })).toBeVisible();

  await admin.reload();
  await expect(row.getByRole("cell").nth(1)).toHaveText("1");
});

test("Spring 2027 Build-Off: closeable storefront banner and accessible landing page", async ({ page }) => {
  await page.route("**/v1/jams", (route) => route.fulfill({ json: { jams: [] } }));
  await page.goto("/");
  const banner = page.getByRole("region", { name: /Spring 2027 Build-Off/ });
  await expect(banner).toBeVisible();
  await expect(banner).toContainText("$1,000");
  await banner.getByRole("button", { name: "Dismiss Build-Off announcement" }).click();
  await expect(banner).toHaveCount(0);
  await page.reload();
  await expect(page.getByRole("region", { name: /Spring 2027 Build-Off/ })).toHaveCount(0);

  await page.goto("/build-off");
  await expect(page.getByRole("heading", { name: "Ship something that slaps.", level: 1 })).toBeVisible();
  await expect(page.locator("#prizes")).toContainText("$1,000");
  await expect(page.locator("#prizes")).toContainText("$500");
  await expect(page.locator("#prizes")).toContainText("$250");
  await expect(page.locator("#prizes")).toContainText("$100 each");
  await expect(page.locator("#prizes")).toContainText("$50 each");
  await expect(page.locator("#rules")).toContainText("Out of Beta by March 31, 2027");
  await expect(page.locator("#rules")).toContainText("Every application submitted is entered");
  await expect(page.locator("#rules")).toContainText("Users may only win one prize across all of their applications");
  await expect(page.locator("#rules")).not.toContainText("One entry per maker");
  await expect(page.locator("#rules")).toContainText("donation box");
  await expect(page.getByRole("button", { name: "Copy Build-Off prompt for your AI agent" })).toBeVisible();
  const axe = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21aa", "wcag22aa"]).analyze();
  expect(axe.violations).toEqual([]);
});
