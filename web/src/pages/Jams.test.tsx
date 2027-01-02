// SPDX-License-Identifier: AGPL-3.0-or-later
// A jam's page: the theme kept until it starts, and entering one of your own new apps.
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { MemoryRouter, Route, Routes } from "react-router";
import { afterEach, describe, expect, it, vi } from "vitest";

import { api, type JamPage as Jam } from "../api";
import { JamPage, Jams } from "./Jams";

const session = vi.hoisted(() => ({ me: { id: "m1" } as { id: string } | null }));
vi.mock("../session", () => ({ useSession: () => session }));
vi.mock("../components/StoreNav", () => ({ StoreFrame: ({ children }: { children: React.ReactNode }) => <main>{children}</main> }));

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  session.me = { id: "m1" };
});

const jam: Jam = {
  slug: "tiny",
  title: "Tiny Worlds",
  theme: "One screen only",
  phase: "running",
  starts_at: "2027-01-02T12:00:00Z",
  ends_at: "2027-01-09T12:00:00Z",
  entries: 0,
  prizes: ["$300"],
  about: "A week of small games.",
  rules: "No sequels.",
  skip_wait: true,
  apps: [],
  mine: {
    entry: null,
    can_enter: [
      { slug: "pond", title: "Pond", in_store: false },
      { slug: "reef", title: "Reef", in_store: true },
    ],
  },
};

const show = () =>
  render(
    <MemoryRouter initialEntries={["/jams/tiny"]}>
      <Routes>
        <Route path="/jams/:slug" element={<JamPage />} />
        <Route path="/jams" element={<Jams />} />
      </Routes>
    </MemoryRouter>,
  );

describe("a jam's page", () => {
  it("enters multiple apps and shows the one-prize-per-user rule", async () => {
    vi.spyOn(api.jams, "one").mockResolvedValue(jam);
    const enter = vi.spyOn(api.jams, "enter").mockResolvedValue({
      ...jam,
      mine: {
        entries: [{ slug: "reef", title: "Reef", in_store: true }],
        entry: { slug: "reef", title: "Reef", in_store: true },
        can_enter: [{ slug: "pond", title: "Pond", in_store: false }],
      },
    });
    show();
    expect(await screen.findByText("Users may only win one prize across all of their applications.")).toBeTruthy();
    fireEvent.change(screen.getByLabelText("Your app"), { target: { value: "reef" } });
    fireEvent.click(screen.getByRole("button", { name: "Enter" }));
    await screen.findByRole("heading", { name: "Your entry" });
    expect(enter).toHaveBeenCalledWith("tiny", "reef");
    expect(screen.getByLabelText("Enter another app")).toBeTruthy();
    await waitFor(() => expect(screen.getByRole("status").textContent).toBe("Reef is entered."));
  });

  it("says an entry that isn't in the store doesn't show, with the way there", async () => {
    vi.spyOn(api.jams, "one").mockResolvedValue({
      ...jam,
      mine: { entry: { slug: "pond", title: "Pond", in_store: false }, can_enter: [] },
    });
    show();
    expect((await screen.findByRole("link", { name: "Put it in the store" })).getAttribute("href")).toBe("/publish/pond/manage");
    expect(screen.getByRole("region", { name: "Your entry" }).textContent).toContain("isn't in the store yet, so it doesn't show here");
  });

  it("asks a visitor to sign in, comes back here, and offers an AI agent prompt", async () => {
    session.me = null;
    vi.spyOn(api.jams, "one").mockResolvedValue({ ...jam, mine: null });
    show();
    expect((await screen.findByRole("link", { name: "Sign in" })).getAttribute("href")).toBe("/signin?return_to=/jams/tiny");
    expect(screen.getByText("Using an AI coding agent? Copy this prompt")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Copy prompt for your AI agent" })).toBeTruthy();
  });

  it("links new-app creation with the jam slug so drafts enter automatically", async () => {
    vi.spyOn(api.jams, "one").mockResolvedValue({ ...jam, mine: { entry: null, can_enter: [] } });
    show();
    expect((await screen.findByRole("link", { name: "Add your app" })).getAttribute("href")).toBe("/publish/new?jam=tiny");
  });

  it("keeps the theme until it starts", async () => {
    vi.spyOn(api.jams, "one").mockResolvedValue({ ...jam, phase: "upcoming", theme: null });
    show();
    await screen.findByText("The theme is a surprise until it starts.");
    expect(screen.queryByRole("heading", { name: "Enter the Build-Off" })).toBeNull();
    expect(screen.queryByRole("region", { name: "Entries" })).toBeNull();
  });
});
