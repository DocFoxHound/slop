// SPDX-License-Identifier: AGPL-3.0-or-later
// Publishing progress as the maker sees it: which lists of files or checks fold away. A download's
// files that weren't checked show open, as they always did; a browser game's checks that a test
// setup doesn't make fold away with the rest.
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import { MemoryRouter } from "react-router";
import { fireEvent } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { api, ApiError, type NewAppLimit, type Release, type ReleaseFile } from "../api";
import { formatDate } from "../format";
import { waitUntil } from "./NewAppLimit";
import { PublishProgress } from "./PublishProgress";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const server = { scanning: false, maker_signatures_required: false };

/** The wait between this maker's new apps (new_app_limit.rs): none running, limit off. */
const noLimit: NewAppLimit = { days: 0, lifted: false, counts: true, wait: null, request: null, can_ask_at: null };

const file = (over: Partial<ReleaseFile> = {}): ReleaseFile => ({
  platform: "windows",
  kind: "archive",
  url: "https://github.com/me/game/releases/download/v1/game.zip",
  file_name: "game.zip",
  exec: "game.exe",
  args: [],
  size_bytes: 10,
  sha256: null,
  provenance: null,
  provenance_problem: null,
  maker_key: null,
  scan_result: null,
  scan_detail: null,
  scan_report: null,
  defender: null,
  cleared: false,
  cleared_reason: null,
  ...over,
});

const release = (over: Partial<Release> = {}): Release => ({
  id: "r1",
  version: "1.0.0",
  commit_sha: "a".repeat(40),
  status: "failed",
  status_reason: "the download answered HTTP 404",
  commit_verified: false,
  created_at: "2026-10-18T00:00:00Z",
  source: "maker",
  auto_approved: false,
  files: [file({ check: "not_checked" }), file({ platform: "linux", file_name: "game.tar.gz", check: "not_checked" })],
  source_checks: null,
  repo_scan: null,
  advisories: [],
  ...over,
});

function show(releases: Release[], plays_in_browser = false) {
  render(
    <MemoryRouter>
      <PublishProgress app={{ slug: "game", stage: "beta", status: "draft", plays_in_browser }} releases={releases} server={server} />
    </MemoryRouter>,
  );
}

describe("Publishing progress's lists", () => {
  it("shows a download's files that weren't checked, open among the checks", () => {
    show([release()]);
    // The checks fold as a whole (the release says what's wrong); in them, these files are open.
    const files = screen.getByText("Windows (.zip)").closest("ul")!;
    expect(files.getAttribute("aria-label")).toBe("Files checked: each file");
    expect(files.closest("details")!.querySelector("summary")!.textContent).toBe("Every check");
    expect(files.textContent).toContain("Windows (.zip) Not checked");
    expect(files.textContent).toContain("Linux (.tar.gz) Not checked");
  });

  it("folds a browser game's checks that passed, or that a test setup doesn't make", () => {
    show(
      [
        release({
          status: "awaiting_review",
          status_reason: undefined,
          files: [],
          play_address: "http://127.0.0.1:9/play/",
          address_checks: {
            https: false,
            public_host: null,
            public_host_skipped: "test_setup",
            bad_links: { listed_by: null, lists_loaded: true },
            status: 200,
            final_address: "http://127.0.0.1:9/play/",
            redirects: 0,
            content_type: "text/html",
            checked_at: "2026-11-07T10:00:00Z",
            ok: true,
            problem: null,
          },
        }),
      ],
      true,
    );
    const checks = document.querySelector('ul[aria-label="Address checked: each check"]')!;
    expect(checks.closest("details")!.querySelector("summary")!.textContent).toBe("Each check");
  });

  it("puts a draft with a published release in the store from its last step, after asking", async () => {
    vi.spyOn(api, "newAppLimit").mockResolvedValue(noLimit);
    const list = vi.spyOn(api, "listApp").mockResolvedValue(undefined);
    const onListed = vi.fn();
    render(
      <MemoryRouter>
        <PublishProgress
          app={{ slug: "game", stage: "beta", status: "draft" }}
          releases={[release({ status: "approved", status_reason: undefined, files: [] })]}
          server={server}
          onListed={onListed}
        />
      </MemoryRouter>,
    );
    // Not yet goes back, with focus on the button again.
    fireEvent.click(screen.getByRole("button", { name: "Put it in the store…" }));
    fireEvent.click(screen.getByRole("button", { name: "Not yet" }));
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Put it in the store…" }));
    fireEvent.click(screen.getByRole("button", { name: "Put it in the store…" }));
    const confirm = screen.getByRole("group", { name: "Put it in the store" });
    expect(confirm.textContent).toContain("Taking it out again is for SLAPorSLOP staff.");
    // No checkbox and no signing in again: one press.
    expect(confirm.querySelector("input")).toBeNull();
    // No limit on new apps: nothing about a turn.
    expect(confirm.textContent).not.toContain("one new app");
    fireEvent.click(screen.getByRole("button", { name: "Yes, put it in the store" }));
    expect(list).toHaveBeenCalledWith("game");
    expect(await screen.findByText("It's in the store.")).toBeTruthy();
    expect(onListed).toHaveBeenCalled();
  });

  it("shows why it can't go in the store when the server says so", async () => {
    vi.spyOn(api, "newAppLimit").mockResolvedValue(noLimit);
    vi.spyOn(api, "listApp").mockRejectedValue(new ApiError(409, "conflict", "Its new pictures are waiting for review."));
    show([release({ status: "approved", status_reason: undefined, files: [] })]);
    fireEvent.click(screen.getByRole("button", { name: "Put it in the store…" }));
    fireEvent.click(screen.getByRole("button", { name: "Yes, put it in the store" }));
    expect((await screen.findByRole("alert")).textContent).toBe("Its new pictures are waiting for review.");
  });

  const approved = () => [release({ status: "approved", status_reason: undefined, files: [] })];
  const wait = { slug: "harbour", title: "Harbour", since: "2026-12-28T09:30:00Z", until: "2027-01-11T09:30:00Z" };

  it("says it's the maker's one new app for the period before they put it in", async () => {
    const limit = vi.spyOn(api, "newAppLimit").mockResolvedValue({ ...noLimit, days: 14 });
    show(approved());
    await waitFor(() => expect(limit).toHaveBeenCalledWith("game"));
    fireEvent.click(await screen.findByRole("button", { name: "Put it in the store…" }));
    const confirm = screen.getByRole("group", { name: "Put it in the store" });
    await waitFor(() =>
      expect(confirm.textContent).toContain(
        "It's your one new app for the next 14 days: another new app of yours can go in after that. Releases and updates never wait.",
      ),
    );
  });

  it("doesn't say so of what doesn't take a turn: a dedicated server, or an account with no wait", async () => {
    const limit = vi.spyOn(api, "newAppLimit").mockResolvedValue({ ...noLimit, days: 14, counts: false });
    show(approved());
    await waitFor(() => expect(limit).toHaveBeenCalled());
    fireEvent.click(await screen.findByRole("button", { name: "Put it in the store…" }));
    expect(screen.getByRole("group", { name: "Put it in the store" }).textContent).not.toContain("one new app");
    cleanup();

    limit.mockResolvedValue({ ...noLimit, days: 14, lifted: true });
    show(approved());
    await waitFor(() => expect(limit).toHaveBeenCalledTimes(2));
    fireEvent.click(await screen.findByRole("button", { name: "Put it in the store…" }));
    expect(screen.getByRole("group", { name: "Put it in the store" }).textContent).not.toContain("one new app");
  });

  it("says when it can go in while the maker's last new app is too recent, and where to ask", async () => {
    vi.spyOn(api, "newAppLimit").mockResolvedValue({ ...noLimit, days: 14, wait });
    show(approved());
    const says = await screen.findByText(`It can go in the store from ${waitUntil(wait.until)}.`);
    expect(says.parentElement!.textContent).toBe(
      `It can go in the store from ${waitUntil(wait.until)}. Each maker puts one new app in the store every 14 days, and you put Harbour in on ${formatDate(wait.since)}. To go sooner, ask SLAPorSLOP staff.`,
    );
    // Nothing to press that would only be refused; asking is one link away.
    expect(screen.queryByRole("button", { name: "Put it in the store…" })).toBeNull();
    expect(screen.getByRole("link", { name: "ask SLAPorSLOP staff" }).getAttribute("href")).toBe("/publish");
  });

  it("shows the wait when another of their apps went in since the page loaded", async () => {
    const limit = vi.spyOn(api, "newAppLimit").mockResolvedValue({ ...noLimit, days: 14 });
    const refusal = "You can put one new app in the store every 14 days. Your last was Harbour, on 28 December 2026.";
    vi.spyOn(api, "listApp").mockRejectedValue(new ApiError(409, "new_app_wait", refusal));
    show(approved());
    fireEvent.click(await screen.findByRole("button", { name: "Put it in the store…" }));
    limit.mockResolvedValue({ ...noLimit, days: 14, wait });
    fireEvent.click(screen.getByRole("button", { name: "Yes, put it in the store" }));
    expect((await screen.findByRole("alert")).textContent).toBe(refusal);
    await screen.findByText(`It can go in the store from ${waitUntil(wait.until)}.`);
    expect(screen.queryByRole("group", { name: "Put it in the store" })).toBeNull();
  });
});
