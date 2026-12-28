// SPDX-License-Identifier: AGPL-3.0-or-later
// One new app in the store per maker every two weeks: while the next waits, the maker's pages say
// until when, and they ask SLAPorSLOP staff to go sooner there.
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { MemoryRouter } from "react-router";
import { afterEach, describe, expect, it, vi } from "vitest";

import { api, ApiError, type NewAppLimit } from "../api";
import { formatDate } from "../format";
import { AskStaffLink, daysText, NewAppLimitNotice, newAppLimitChanged, waitUntil } from "./NewAppLimit";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const free: NewAppLimit = { days: 14, lifted: false, counts: true, wait: null, request: null, can_ask_at: null };
const waiting: NewAppLimit = {
  ...free,
  wait: { slug: "harbour", title: "Harbour", since: "2026-12-28T09:30:00Z", until: "2027-01-11T09:30:00Z" },
};
const asked: NewAppLimit = {
  ...waiting,
  request: { id: "q1", reason: "It's for the jam.\nTwo entries.", created_at: "2026-12-29T10:00:00Z", status: "open", note: null, decided_at: null },
};

const show = (app?: string) =>
  render(
    <MemoryRouter>
      <NewAppLimitNotice app={app} />
    </MemoryRouter>,
  );

describe("the wait between new apps", () => {
  it("says nothing while the next new app can go in", async () => {
    const load = vi.spyOn(api, "newAppLimit").mockResolvedValue(free);
    const { container } = show();
    await waitFor(() => expect(load).toHaveBeenCalledWith(undefined));
    expect(container.textContent).toBe("");
  });

  it("says until when, why, and what never waits", async () => {
    vi.spyOn(api, "newAppLimit").mockResolvedValue(waiting);
    show();
    const notice = await screen.findByRole("region", { name: `Your next new app can go in the store from ${waitUntil(waiting.wait!.until)}` });
    expect(notice.id).toBe("new-app-wait");
    expect(notice.textContent).toContain(
      `each maker puts one new app in it every 14 days. Your last was Harbour, on ${formatDate("2026-12-28T09:30:00Z")}.`,
    );
    expect(notice.textContent).toContain("Releases and updates of apps already in the store never wait");
    expect(screen.getByRole("link", { name: "Harbour" }).getAttribute("href")).toBe("/publish/harbour/manage");
  });

  it("asks about the app whose pages it's on", async () => {
    const load = vi.spyOn(api, "newAppLimit").mockResolvedValue(waiting);
    show("tidepool");
    await screen.findByRole("region", { name: /^This app can go in the store from / });
    expect(load).toHaveBeenCalledWith("tidepool");
  });

  it("sends the reason to staff, then shows the request and lets them take it back", async () => {
    const load = vi.spyOn(api, "newAppLimit").mockResolvedValueOnce(waiting).mockResolvedValue(asked);
    const ask = vi.spyOn(api, "askNewApp").mockResolvedValue(asked);
    const withdraw = vi.spyOn(api, "withdrawNewAppRequest").mockResolvedValue(waiting);
    show();
    fireEvent.click(await screen.findByRole("button", { name: "Ask to go sooner…" }));
    const send = screen.getByRole("button", { name: "Send to SLAPorSLOP staff" }) as HTMLButtonElement;
    // Nothing to send yet.
    expect(send.disabled).toBe(true);
    const field = screen.getByRole("textbox", { name: "Why do you need to put a new app in sooner?" });
    expect(field.getAttribute("maxlength")).toBe("2000");
    fireEvent.change(field, { target: { value: "  It's for the jam.\nTwo entries.  " } });
    fireEvent.click(send);

    const said = await screen.findByRole("status");
    expect(said.textContent).toBe("Sent. SLAPorSLOP staff answer in your notifications.");
    // The button that did it is gone: what happened has the focus.
    await waitFor(() => expect(document.activeElement).toBe(said));
    expect(ask).toHaveBeenCalledWith("It's for the jam.\nTwo entries.");
    await screen.findByText(`You asked SLAPorSLOP staff to go sooner on ${formatDate(asked.request!.created_at)}.`);
    expect(screen.getByText(/It's for the jam\./).className).toContain("pre-wrap");
    // One request at a time.
    expect(screen.queryByRole("button", { name: /Ask/ })).toBeNull();

    load.mockResolvedValue(waiting);
    fireEvent.click(screen.getByRole("button", { name: "Take the request back" }));
    await waitFor(() => expect(screen.getByRole("status").textContent).toBe("You took the request back."));
    expect(withdraw).toHaveBeenCalledTimes(1);
    await screen.findByRole("button", { name: "Ask to go sooner…" });
  });

  it("puts a refused reason on the field, and keeps what they wrote", async () => {
    vi.spyOn(api, "newAppLimit").mockResolvedValue(waiting);
    vi.spyOn(api, "askNewApp").mockRejectedValue(new ApiError(422, "invalid", "Say why in up to 2000 characters.", "reason"));
    show();
    fireEvent.click(await screen.findByRole("button", { name: "Ask to go sooner…" }));
    const field = screen.getByRole("textbox", { name: "Why do you need to put a new app in sooner?" }) as HTMLTextAreaElement;
    fireEvent.change(field, { target: { value: "please" } });
    fireEvent.click(screen.getByRole("button", { name: "Send to SLAPorSLOP staff" }));
    const error = await screen.findByRole("alert");
    expect(error.textContent).toBe("Say why in up to 2000 characters.");
    expect(field.getAttribute("aria-invalid")).toBe("true");
    expect(field.getAttribute("aria-describedby")).toContain(error.id);
    expect(field.value).toBe("please");
  });

  it("shows what's true now when the request is out of date", async () => {
    const load = vi.spyOn(api, "newAppLimit").mockResolvedValue(waiting);
    vi.spyOn(api, "askNewApp").mockRejectedValue(
      new ApiError(409, "conflict", "You can put a new app in the store now: there's nothing to ask for."),
    );
    const { container } = show();
    fireEvent.click(await screen.findByRole("button", { name: "Ask to go sooner…" }));
    fireEvent.change(screen.getByRole("textbox"), { target: { value: "please" } });
    // Staff switched the limit off meanwhile.
    load.mockResolvedValue(free);
    fireEvent.click(screen.getByRole("button", { name: "Send to SLAPorSLOP staff" }));
    await waitFor(() => expect(container.textContent).toBe(""));
  });

  it("shows staff's no with their reason, and when the maker can ask again", async () => {
    const declined: NewAppLimit = {
      ...waiting,
      request: { ...asked.request!, status: "declined", note: "Two a fortnight is the jam's own rule.", decided_at: "2026-12-30T08:00:00Z" },
      can_ask_at: "2026-12-31T08:00:00Z",
    };
    const load = vi.spyOn(api, "newAppLimit").mockResolvedValue(declined);
    const first = show();
    const notice = await screen.findByRole("region");
    expect(notice.textContent).toContain(
      `SLAPorSLOP staff said no on ${formatDate("2026-12-30T08:00:00Z")}: Two a fortnight is the jam's own rule. You can ask again from ${waitUntil("2026-12-31T08:00:00Z")}.`,
    );
    // Not before then.
    expect(screen.queryByRole("button")).toBeNull();
    first.unmount();

    // A day on, they can.
    load.mockResolvedValue({ ...declined, can_ask_at: null });
    show();
    await screen.findByRole("button", { name: "Ask again…" });
  });

  it("reloads wherever it's shown when a listing or a request changes it", async () => {
    const load = vi.spyOn(api, "newAppLimit").mockResolvedValueOnce(free).mockResolvedValue(waiting);
    show();
    await waitFor(() => expect(load).toHaveBeenCalledTimes(1));
    newAppLimitChanged();
    await screen.findByRole("region", { name: /^Your next new app can go in the store from / });
  });
});

describe("ask SLAPorSLOP staff", () => {
  it("leads to the notice on this page, and to Your apps without one", async () => {
    vi.spyOn(api, "newAppLimit").mockResolvedValue(waiting);
    const scroll = vi.fn();
    Element.prototype.scrollIntoView = scroll;
    render(
      <MemoryRouter>
        <NewAppLimitNotice />
        <AskStaffLink />
      </MemoryRouter>,
    );
    const link = screen.getByRole("link", { name: "ask SLAPorSLOP staff" });
    expect(link.getAttribute("href")).toBe("/publish");
    const notice = await screen.findByRole("region");
    fireEvent.click(link);
    expect(scroll).toHaveBeenCalledTimes(1);
    expect(document.activeElement).toBe(notice);
  });
});

describe("the wording", () => {
  it("counts days", () => {
    expect(daysText(1)).toBe("1 day");
    expect(daysText(14)).toBe("14 days");
  });
});
