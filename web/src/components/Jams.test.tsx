// SPDX-License-Identifier: AGPL-3.0-or-later
// Game jams outside their own pages: the front page's notice, and entering from Manage. And the
// code for the rating badge.
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { MemoryRouter } from "react-router";
import { afterEach, describe, expect, it, vi } from "vitest";

import { api, ApiError, type JamPage, type JamSummary } from "../api";
import { JamNotice, JamPanel, jamToAnnounce } from "./Jams";
import { waitUntil } from "./NewAppLimit";
import { badgeCode } from "./RatingBadge";

afterEach(() => {
  cleanup();
  window.localStorage.clear();
  vi.restoreAllMocks();
});

const running: JamSummary = {
  slug: "tiny",
  title: "Tiny Worlds",
  theme: "One screen only",
  phase: "running",
  starts_at: "2027-01-02T12:00:00Z",
  ends_at: "2027-01-09T12:00:00Z",
  entries: 2,
  prizes: ["$300", "$100"],
};
const upcoming: JamSummary = { ...running, slug: "next", title: "Next Jam", theme: null, phase: "upcoming", starts_at: "2027-02-01T12:00:00Z" };
const page: JamPage = {
  ...running,
  about: "",
  rules: "",
  skip_wait: true,
  apps: [],
  mine: { entry: null, can_enter: [{ slug: "pond", title: "Pond", in_store: false }] },
};

describe("the front page's jam notice", () => {
  it("announces the running jam, one starting within two weeks, or recent winners", () => {
    const endedWithWinners: JamSummary = {
      ...running,
      slug: "past",
      title: "Past Jam",
      phase: "ended",
      ends_at: "2027-01-09T12:00:00Z",
      winners: [{ slug: "pond", title: "Pond", prize: "1st Place" }],
    };
    expect(jamToAnnounce([running, upcoming])).toBe(running);
    expect(jamToAnnounce([upcoming], Date.parse("2027-01-20T12:00:00Z"))).toBe(upcoming);
    expect(jamToAnnounce([upcoming], Date.parse("2027-01-10T12:00:00Z"))).toBeUndefined();
    expect(jamToAnnounce([{ ...running, phase: "ended", winners: [] }])).toBeUndefined();
    expect(jamToAnnounce([endedWithWinners], Date.parse("2027-01-20T12:00:00Z"))).toBe(endedWithWinners);
    expect(jamToAnnounce([endedWithWinners], Date.parse("2027-03-01T12:00:00Z"))).toBeUndefined();
  });

  it("shows prizes, theme, end date and entry CTAs for a running Build-Off", async () => {
    vi.spyOn(api.jams, "list").mockResolvedValue([running]);
    render(<JamNotice />, { wrapper: MemoryRouter });
    const notice = await screen.findByRole("region", { name: "Build-Off on now: Tiny Worlds" });
    expect(notice.textContent).toContain("Top prize: $300 · 2 prizes");
    expect(notice.textContent).toContain(`The theme is One screen only. Ends ${waitUntil(running.ends_at)}. 2 entries so far`);
    expect(screen.getByRole("link", { name: "Tiny Worlds" }).getAttribute("href")).toBe("/jams/tiny");
    expect(screen.getByRole("link", { name: "Enter the Build-Off" }).getAttribute("href")).toBe("/jams/tiny#enter");
    expect(screen.getByRole("link", { name: "Play entries (2)" }).getAttribute("href")).toBe("/jams/tiny#entries");
  });

  it("shows a winners banner for a recently ended Build-Off with prizes", async () => {
    const recentEnd = new Date(Date.now() - 2 * 86_400_000).toISOString();
    vi.spyOn(api.jams, "list").mockResolvedValue([
      {
        ...running,
        slug: "spring",
        title: "Spring Build-Off",
        phase: "ended",
        ends_at: recentEnd,
        winners: [{ slug: "pond", title: "Pond", prize: "1st Place" }],
      },
    ]);
    render(<JamNotice />, { wrapper: MemoryRouter });
    const notice = await screen.findByRole("region", { name: "Build-Off winners: Spring Build-Off" });
    expect(notice.textContent).toContain("BUILD-OFF WINNERS");
    expect(screen.getByRole("link", { name: /Pond · 1st Place/ }).getAttribute("href")).toBe("/app/pond");
    expect(screen.getByRole("link", { name: "See all entries" }).getAttribute("href")).toBe("/jams/spring");
  });

  it("shows the closeable Spring 2027 Build-Off announcement when no admin jam exists, and remembers dismissal", async () => {
    vi.spyOn(api.jams, "list").mockResolvedValue([]);
    const { unmount } = render(<JamNotice />, { wrapper: MemoryRouter });
    const notice = await screen.findByRole("region", { name: "Spring 2027 Build-Off: Ship something that slaps" });
    expect(notice.textContent).toContain("$1,000 1st Prize");
    expect(screen.getByRole("link", { name: "See rules & prizes" }).getAttribute("href")).toBe("/build-off");
    fireEvent.click(screen.getByRole("button", { name: "Dismiss Build-Off announcement" }));
    expect(screen.queryByRole("region", { name: /Spring 2027 Build-Off/ })).toBeNull();
    unmount();

    render(<JamNotice />, { wrapper: MemoryRouter });
    await waitFor(() => expect(api.jams.list).toHaveBeenCalledTimes(2));
    expect(screen.queryByRole("region", { name: /Spring 2027 Build-Off/ })).toBeNull();
  });
});

describe("a jam on an app's Manage page", () => {
  it("enters the app, then takes it out", async () => {
    vi.spyOn(api.jams, "list").mockResolvedValue([running, upcoming]);
    const one = vi.spyOn(api.jams, "one").mockResolvedValue(page);
    const enter = vi.spyOn(api.jams, "enter").mockResolvedValue({
      ...page,
      mine: { entries: [{ slug: "pond", title: "Pond", in_store: false }], entry: { slug: "pond", title: "Pond", in_store: false }, can_enter: [] },
    });
    const leave = vi.spyOn(api.jams, "leave").mockResolvedValue(page);
    const told = vi.fn();
    window.addEventListener("slop:new-app-limit", told);
    render(<JamPanel slug="pond" title="Pond" />, { wrapper: MemoryRouter });
    fireEvent.click(await screen.findByRole("button", { name: "Enter this app" }));
    await screen.findByText("This app is entered in the Build-Off.");
    expect(one).toHaveBeenCalledExactlyOnceWith("tiny");
    expect(enter).toHaveBeenCalledWith("tiny", "pond");
    expect(told).toHaveBeenCalledTimes(1);
    expect(screen.getByRole("region").textContent).toContain("shows among the entries once it's in the store. Entries don't wait");
    await waitFor(() => expect(document.activeElement).toBe(screen.getByRole("status")));
    fireEvent.click(screen.getByRole("button", { name: "Take it out of the Build-Off" }));
    await screen.findByRole("button", { name: "Enter this app" });
    expect(leave).toHaveBeenCalledWith("tiny", "pond");
    window.removeEventListener("slop:new-app-limit", told);
  });

  it("says why an app couldn't enter", async () => {
    vi.spyOn(api.jams, "list").mockResolvedValue([running]);
    vi.spyOn(api.jams, "one").mockResolvedValue(page);
    vi.spyOn(api.jams, "enter").mockRejectedValue(new ApiError(409, "conflict", "This jam has ended."));
    render(<JamPanel slug="pond" title="Pond" />, { wrapper: MemoryRouter });
    fireEvent.click(await screen.findByRole("button", { name: "Enter this app" }));
    expect((await screen.findByRole("alert")).textContent).toBe("This jam has ended.");
  });

  it("isn't there for an app that can't enter", async () => {
    vi.spyOn(api.jams, "list").mockResolvedValue([running]);
    const one = vi.spyOn(api.jams, "one").mockResolvedValue(page);
    const { container } = render(<JamPanel slug="old-app" title="Old" />, { wrapper: MemoryRouter });
    await waitFor(() => expect(one).toHaveBeenCalled());
    await one.mock.results[0].value;
    expect(container.textContent).toBe("");
  });
});

it("the badge's code shows the rating and opens the store page", () => {
  expect(badgeCode("https://slopai.games", "pond")).toEqual({
    markdown: "[![Rate me on SLAPorSLOP](https://slopai.games/badge/pond.svg)](https://slopai.games/app/pond?from=badge)",
    html: '<a href="https://slopai.games/app/pond?from=badge"><img src="https://slopai.games/badge/pond.svg" alt="Rate me on SLAPorSLOP" height="20"></a>',
  });
});
