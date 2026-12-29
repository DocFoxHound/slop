// SPDX-License-Identifier: AGPL-3.0-or-later
// Asking for a private app to go public is a new app in the store: it takes the maker's turn, and
// waits while their last new app is too recent (new_app_limit.rs).
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { MemoryRouter } from "react-router";
import { afterEach, describe, expect, it, vi } from "vitest";

import { api, ApiError, type NewAppLimit } from "../api";
import { waitUntil } from "../components/NewAppLimit";
import { formatDate } from "../format";
import { GoPublic } from "./AppSettings";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const free: NewAppLimit = { days: 14, lifted: false, counts: true, wait: null, request: null, can_ask_at: null };
const wait = { slug: "harbour", title: "Harbour", since: "2026-12-28T09:30:00Z", until: "2027-01-11T09:30:00Z" };

const show = (requested = false) => {
  const onChanged = vi.fn();
  render(
    <MemoryRouter>
      <GoPublic slug="tidepool" requested={requested} onChanged={onChanged} />
    </MemoryRouter>,
  );
  return onChanged;
};

describe("Make it public", () => {
  it("says asking takes the maker's turn, then asks", async () => {
    const limit = vi.spyOn(api, "newAppLimit").mockResolvedValue(free);
    const ask = vi.spyOn(api, "makePublic").mockResolvedValue(undefined as never);
    const onChanged = show();
    await screen.findByText("Asking makes it your one new app for the next 14 days: another new app of yours can go in after that.");
    expect(limit).toHaveBeenCalledWith("tidepool");
    fireEvent.click(screen.getByRole("button", { name: "Ask to make it public" }));
    await waitFor(() => expect(onChanged).toHaveBeenCalledTimes(1));
    expect(ask).toHaveBeenCalledWith("tidepool");
  });

  it("says nothing about a turn with the limit off", async () => {
    const limit = vi.spyOn(api, "newAppLimit").mockResolvedValue({ ...free, days: 0 });
    show();
    await waitFor(() => expect(limit).toHaveBeenCalled());
    await screen.findByRole("button", { name: "Ask to make it public" });
    expect(screen.queryByText(/one new app/)).toBeNull();
  });

  it("says from when they can ask while their last new app is too recent, and where to go sooner", async () => {
    vi.spyOn(api, "newAppLimit").mockResolvedValue({ ...free, wait });
    show();
    const says = await screen.findByText(`You can ask from ${waitUntil(wait.until)}.`);
    expect(says.parentElement!.textContent).toBe(
      `You can ask from ${waitUntil(wait.until)}. Each maker puts one new app in the store every 14 days, and you put Harbour in on ${formatDate(wait.since)}. To go sooner, ask SLAPorSLOP staff.`,
    );
    expect(screen.queryByRole("button", { name: "Ask to make it public" })).toBeNull();
    expect(screen.getByRole("link", { name: "ask SLAPorSLOP staff" }).getAttribute("href")).toBe("/publish");
  });

  it("shows the wait when another of their apps went in since the page loaded", async () => {
    const limit = vi.spyOn(api, "newAppLimit").mockResolvedValue(free);
    vi.spyOn(api, "makePublic").mockRejectedValue(new ApiError(409, "new_app_wait", "You can put one new app in the store every 14 days."));
    show();
    const button = await screen.findByRole("button", { name: "Ask to make it public" });
    limit.mockResolvedValue({ ...free, wait });
    fireEvent.click(button);
    await screen.findByText(`You can ask from ${waitUntil(wait.until)}.`);
  });

  it("keeps Keep it private there for an app that already asked, whatever the wait", async () => {
    // Its own request is the maker's newest new app: nothing waits on it.
    vi.spyOn(api, "newAppLimit").mockResolvedValue({ ...free, counts: false });
    const cancel = vi.spyOn(api, "cancelMakePublic").mockResolvedValue(undefined as never);
    const onChanged = show(true);
    fireEvent.click(screen.getByRole("button", { name: "Keep it private" }));
    await waitFor(() => expect(onChanged).toHaveBeenCalledTimes(1));
    expect(cancel).toHaveBeenCalledWith("tidepool");
  });
});
