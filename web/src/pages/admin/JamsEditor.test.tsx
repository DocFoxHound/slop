// SPDX-License-Identifier: AGPL-3.0-or-later
// Staff make jams, give prizes and take entries out; and make the links SLAPorSLOP hands out.
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { MemoryRouter } from "react-router";
import { afterEach, describe, expect, it, vi } from "vitest";

import { api, type AdminJam, type Campaign } from "../../api";
import { CampaignsEditor, pageOf } from "./Campaigns";
import { JamsEditor, localInput } from "./JamsEditor";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const jam: AdminJam = {
  slug: "tiny",
  title: "Tiny Worlds",
  theme: "One screen only",
  about: "",
  rules: "",
  prizes: ["$300", "$100"],
  starts_at: "2027-01-02T12:00:00Z",
  ends_at: "2027-01-09T12:00:00Z",
  published: true,
  skip_wait: false,
  phase: "running",
  entries: [{ slug: "pond", title: "Pond", maker_id: "m1", maker: "Ada", in_store: false, entered_at: "2027-01-03T12:00:00Z", prize: null }],
};

const type = (label: RegExp | string, value: string, within_ = screen as Pick<typeof screen, "getByLabelText">) =>
  fireEvent.change(within_.getByLabelText(label), { target: { value } });

describe("Game jams", () => {
  it("makes a jam with its dates in the staff member's time zone", async () => {
    vi.spyOn(api.admin, "jams").mockResolvedValue([]);
    const create = vi.spyOn(api.admin, "createJam").mockResolvedValue([jam]);
    render(<JamsEditor />, { wrapper: MemoryRouter });
    await screen.findByText("No Build-Offs yet.");
    fireEvent.click(screen.getByRole("button", { name: "New Build-Off" }));
    type(/^Address/, "Tiny");
    type("Name", "Tiny Worlds");
    type(/^Theme/, "One screen only");
    type(/^Starts/, localInput(jam.starts_at));
    type(/^Ends/, localInput(jam.ends_at));
    type(/^Prizes/, "$300\n\n $100 ");
    fireEvent.click(screen.getByLabelText("Published: everyone can see it"));
    fireEvent.click(screen.getByRole("button", { name: "Make the Build-Off" }));
    await screen.findByText("Tiny Worlds");
    expect(create).toHaveBeenCalledWith({
      slug: "tiny",
      title: "Tiny Worlds",
      theme: "One screen only",
      about: "",
      rules: "",
      prizes: ["$300", "$100"],
      starts_at: "2027-01-02T12:00:00.000Z",
      ends_at: "2027-01-09T12:00:00.000Z",
      published: true,
      skip_wait: false,
    });
  });

  it("gives a prize, and takes an entry out with a reason", async () => {
    vi.spyOn(api.admin, "jams").mockResolvedValue([jam]);
    const prize = vi
      .spyOn(api.admin, "setJamPrize")
      .mockResolvedValue([{ ...jam, entries: [{ ...jam.entries[0], prize: "First place" }] }]);
    const remove = vi.spyOn(api.admin, "removeJamEntry").mockResolvedValue([{ ...jam, entries: [] }]);
    render(<JamsEditor />, { wrapper: MemoryRouter });
    await screen.findByText("NOT IN THE STORE: HIDDEN");
    type("Prize for Pond", "First place");
    fireEvent.click(screen.getByRole("button", { name: "Give prize" }));
    await waitFor(() => expect(prize).toHaveBeenCalledWith("tiny", "pond", "First place"));
    // Cleared, it's taken back.
    await waitFor(() => expect((screen.getByLabelText("Prize for Pond") as HTMLInputElement).value).toBe("First place"));
    type("Prize for Pond", "");
    fireEvent.click(screen.getByRole("button", { name: "Take prize back" }));
    await waitFor(() => expect(prize).toHaveBeenLastCalledWith("tiny", "pond", null));

    await waitFor(() => expect((screen.getByRole("button", { name: "Take Pond out" }) as HTMLButtonElement).disabled).toBe(false));
    fireEvent.click(screen.getByRole("button", { name: "Take Pond out" }));
    fireEvent.change(screen.getByPlaceholderText("Why, for the maker"), { target: { value: "Made last year." } });
    fireEvent.submit(screen.getByPlaceholderText("Why, for the maker"));
    await waitFor(() => expect(remove).toHaveBeenCalledWith("tiny", "pond", "Made last year."));
  });

  it("keeps what's being typed in one jam's form when an entry changes", async () => {
    vi.spyOn(api.admin, "jams").mockResolvedValue([jam]);
    vi.spyOn(api.admin, "setJamPrize").mockResolvedValue([{ ...jam, entries: [{ ...jam.entries[0], prize: "First" }] }]);
    render(<JamsEditor />, { wrapper: MemoryRouter });
    const form = await screen.findByRole("form", { name: "Change Tiny Worlds" });
    type("Name", "Tinier Worlds", within(form));
    type("Prize for Pond", "First");
    fireEvent.click(screen.getByRole("button", { name: "Give prize" }));
    await waitFor(() => expect((screen.getByLabelText("Prize for Pond") as HTMLInputElement).value).toBe("First"));
    expect((within(form).getByLabelText("Name") as HTMLInputElement).value).toBe("Tinier Worlds");
  });

  it("shortlists contestants and filters by shortlist and winners", async () => {
    const two: AdminJam = {
      ...jam,
      entries: [
        { ...jam.entries[0], slug: "pond", title: "Pond", shortlisted: false, prize: null },
        { ...jam.entries[0], slug: "reef", title: "Reef", shortlisted: true, prize: "1st Place" },
      ],
    };
    vi.spyOn(api.admin, "jams").mockResolvedValue([two]);
    const shortlist = vi.spyOn(api.admin, "setJamShortlist").mockResolvedValue([
      {
        ...two,
        entries: [
          { ...two.entries[0], shortlisted: true },
          two.entries[1],
        ],
      },
    ]);
    render(<JamsEditor />, { wrapper: MemoryRouter });
    const btn = await screen.findByRole("button", { name: /Shortlist Pond/ });
    expect(btn.getAttribute("aria-pressed")).toBe("false");
    fireEvent.click(btn);
    await waitFor(() => expect(shortlist).toHaveBeenCalledWith("tiny", "pond", true));
    await screen.findByRole("button", { name: "Shortlisted (2)" });
    fireEvent.click(screen.getByRole("button", { name: "Winners (1)" }));
    expect(screen.queryByRole("link", { name: "Pond" })).toBeNull();
    expect(screen.getByRole("link", { name: "Reef" })).toBeTruthy();
  });
});

const link: Campaign = {
  tag: "reddit-launch",
  name: "Reddit launch post",
  path: "/jams/tiny",
  built_in: false,
  created_at: "2027-01-01T00:00:00Z",
  visits: 1200,
  visits_30d: 900,
  signups: 31,
  makers: 4,
  link: "https://slopai.games/jams/tiny?from=reddit-launch",
};
const badge: Campaign = { ...link, tag: "badge", name: "Rating badge", built_in: true };

describe("Links we hand out", () => {
  it("shows what each brought, and removes only staff's own", async () => {
    vi.spyOn(api.admin, "campaigns").mockResolvedValue([badge, link]);
    const remove = vi.spyOn(api.admin, "deleteCampaign").mockResolvedValue([badge]);
    vi.spyOn(window, "confirm").mockReturnValue(true);
    render(<CampaignsEditor />, { wrapper: MemoryRouter });
    const row = (await screen.findByText("Reddit launch post")).closest("tr")!;
    expect([...row.cells].slice(1, 5).map((c) => c.textContent)).toEqual([(1200).toLocaleString(), "900", "31", "4"]);
    expect(screen.queryByRole("button", { name: "Remove Rating badge" })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Remove Reddit launch post" }));
    await waitFor(() => expect(screen.queryByText("Reddit launch post")).toBeNull());
    expect(remove).toHaveBeenCalledWith("reddit-launch");
  });

  it("makes a link to a page pasted whole", async () => {
    vi.spyOn(api.admin, "campaigns").mockResolvedValue([badge]);
    const create = vi.spyOn(api.admin, "createCampaign").mockResolvedValue([badge, link]);
    render(<CampaignsEditor />, { wrapper: MemoryRouter });
    type("What it's for", "Reddit launch post");
    type(/^Tag/, "Reddit-Launch");
    type(/^Page it opens/, "https://slopai.games/jams/tiny");
    fireEvent.click(screen.getByRole("button", { name: "Make the link" }));
    await screen.findByText("Reddit launch post");
    expect(create).toHaveBeenCalledWith({ tag: "reddit-launch", name: "Reddit launch post", path: "/jams/tiny" });
    expect([pageOf(""), pageOf("jams"), pageOf("https://slopai.games")]).toEqual(["/", "/jams", "/"]);
  });
});
