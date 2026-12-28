// SPDX-License-Identifier: AGPL-3.0-or-later
// One new app in the store per maker every two weeks (crates/slop-api/src/new_app_limit.rs): staff
// set the days, a maker's second new app waits, they ask to go sooner from their publishing pages,
// staff allow one more, and it goes in. The seed switches the limit off for every other test
// (e2e_server/seed.rs); it's off again after this file. The apps are Cleo's, and leave the store.
import AxeBuilder from "@axe-core/playwright";
import type { Page } from "@playwright/test";

import { closePages, inbox, inboxRow, newPage, ok, tag } from "./admin-helpers";
import { expect, signIn, test } from "./fixtures";
import { delist, draftApp, list } from "./store-helpers";

const t = tag();
const first = `pace-one-${t}`;
const second = `pace-two-${t}`;

test.afterEach(closePages);
test.afterAll(async () => {
  await ok("admin", "PUT", "/v1/admin/new-app-limit", { days: 0 });
  await delist(first, second);
});

async function axe(page: Page) {
  await page.waitForLoadState("networkidle");
  const results = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"]).analyze();
  const serious = results.violations
    .filter((v) => v.impact === "serious" || v.impact === "critical")
    .map((v) => `${v.id}: ${v.help} (${v.nodes.map((n) => n.target.join(" ")).slice(0, 3).join(", ")})`);
  expect(serious, serious.join("\n")).toEqual([]);
}

test("a maker's second new app waits, they ask staff from their pages, and staff allow it", async ({ browser }) => {
  await draftApp(first, "Pace One", { who: "client", stage: "coming_soon" });
  await draftApp(second, "Pace Two", { who: "client", stage: "coming_soon" });
  await list(first, "client");

  // Staff set the wait on the front page's tab.
  const admin = await newPage(browser);
  await signIn(admin, "admin");
  await admin.goto("/admin?tab=store");
  const setting = admin.locator("details").filter({ hasText: "New apps per maker" });
  await expect(setting.locator("summary")).toContainText("(no limit)");
  await setting.getByRole("spinbutton", { name: "Days between a maker's new apps" }).fill("14");
  await setting.getByRole("button", { name: "Save" }).click();
  await expect(setting.getByRole("status")).toHaveText("Saved.");
  await expect(setting.locator("summary")).toContainText("(one every 14 days)");

  // The second app can't go in yet: its Manage page says so, and leads to asking.
  const maker = await newPage(browser);
  await signIn(maker, "client");
  await maker.goto(`/publish/${second}/manage`);
  const step = maker.getByRole("region", { name: "Not in the store yet" });
  await expect(step).toContainText("Each maker puts one new app in the store every 14 days, and you put Pace One in on");
  await expect(step.getByRole("button", { name: "Put it in the store…" })).toHaveCount(0);
  await step.getByRole("link", { name: "ask SLAPorSLOP staff" }).click();
  const notice = maker.getByRole("region", { name: /^This app can go in the store from / });
  await expect(notice).toBeFocused();
  await axe(maker);

  // Your apps says it too, and asks there.
  await maker.goto("/publish");
  const mine = maker.getByRole("region", { name: /^Your next new app can go in the store from / });
  await mine.getByRole("button", { name: "Ask to go sooner…" }).click();
  const why = mine.getByRole("textbox", { name: "Why do you need to put a new app in sooner?" });
  await expect(why).toBeFocused();
  await axe(maker);
  await why.fill(`The jam ends on Friday (${t}).`);
  await mine.getByRole("button", { name: "Send to SLAPorSLOP staff" }).click();
  await expect(mine.getByRole("status")).toHaveText("Sent. SLAPorSLOP staff answer in your notifications.");
  await expect(mine.getByRole("button", { name: "Take the request back" })).toBeVisible();

  // Staff find it in the review queue, and allow one more from its card.
  await admin.goto(inbox("newapps"));
  const row = inboxRow(admin, `The jam ends on Friday (${t}).`);
  await expect(row).toContainText("Cleo Client");
  await expect(row).toContainText(/waits 14 more days/i);
  await row.getByRole("link", { name: /Cleo Client/ }).click();
  await expect(admin.getByText(/Their last new app was Pace One, on/)).toBeVisible();
  await axe(admin);
  await admin.getByRole("button", { name: "Allow one more now" }).click();
  await expect(row).toHaveCount(0);

  // The maker hears, and the second app goes in; then the wait starts again.
  await maker.goto(`/publish/${second}/manage`);
  await expect(notice).toHaveCount(0);
  await step.getByRole("button", { name: "Put it in the store…" }).click();
  await expect(step.getByRole("group", { name: "Put it in the store" })).toContainText("It's your one new app for the next 14 days");
  await step.getByRole("button", { name: "Yes, put it in the store" }).click();
  await expect(maker.locator(".maker-head")).toContainText("IN THE STORE");
  await maker.goto("/publish");
  await expect(mine).toContainText("Your last was Pace Two, on");
});
