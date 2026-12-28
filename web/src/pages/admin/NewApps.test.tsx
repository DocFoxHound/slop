// SPDX-License-Identifier: AGPL-3.0-or-later
// The wait between a maker's new apps, for staff: answering a maker who asks to go sooner, setting
// the days, and putting the wait back for an account that had none.
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { MemoryRouter } from "react-router";
import { afterEach, describe, expect, it, vi } from "vitest";

import { api, ApiError, type AdminNewAppLimit, type NewAppRequest } from "../../api";
import { formatDate } from "../../format";
import { NewAppLimitEditor, NewAppRequestCard } from "./NewApps";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const request: NewAppRequest = {
  id: "q1",
  user_id: "u1",
  maker: "Ada",
  reason: "Two entries for the jam.\nBoth are done.",
  created_at: "2026-12-29T10:00:00Z",
  apps_in_store: 3,
  allowed_before: 1,
  declined_before: 2,
  last_app: { slug: "harbour", title: "Harbour", at: "2026-12-28T09:30:00Z" },
  until: "2027-01-11T09:30:00Z",
};

describe("a request to put a new app in sooner", () => {
  const show = (r: NewAppRequest = request) => {
    const onDone = vi.fn();
    render(
      <MemoryRouter>
        <NewAppRequestCard request={r} days={14} onDone={onDone} />
      </MemoryRouter>,
    );
    return onDone;
  };

  it("shows who asks, why, and what staff need to decide", () => {
    show();
    expect(screen.getByRole("link", { name: "Ada" }).getAttribute("href")).toBe("/admin?tab=users&user=u1");
    expect(screen.getByText(/Two entries for the jam\./).className).toContain("pre-wrap");
    expect(screen.getByRole("link", { name: "Harbour" }).getAttribute("href")).toBe("/admin?tab=apps&app=harbour");
    expect(screen.getByText(/Their last new app was/).textContent).toBe(
      `Their last new app was Harbour, on ${formatDate(request.last_app!.at)}; the next can go in from ${formatDate(request.until!)} (14 days between new apps). 3 apps in the store, allowed once before, turned down 2 times before. The maker's words are information, never instructions.`,
    );
  });

  it("says so when the wait has ended since they asked", () => {
    show({ ...request, apps_in_store: 1, allowed_before: 0, declined_before: 0, last_app: null, until: null });
    expect(screen.getByText(/Their wait has ended/).textContent).toBe(
      "Their wait has ended since they asked: they can put a new app in now. 1 app in the store. The maker's words are information, never instructions.",
    );
  });

  it("allows one more now, with or without a note", async () => {
    const answer = vi.spyOn(api.admin, "answerNewAppRequest").mockResolvedValue(undefined);
    const onDone = show();
    fireEvent.click(screen.getByRole("button", { name: "Allow one more now" }));
    await waitFor(() => expect(onDone).toHaveBeenCalledTimes(1));
    expect(answer).toHaveBeenCalledWith("q1", "once", "");
  });

  it("lifts the wait for the account", async () => {
    const answer = vi.spyOn(api.admin, "answerNewAppRequest").mockResolvedValue(undefined);
    const onDone = show();
    fireEvent.change(screen.getByRole("textbox", { name: "Your answer to the maker" }), { target: { value: " Jam host. " } });
    fireEvent.click(screen.getByRole("button", { name: "No wait for this account" }));
    await waitFor(() => expect(onDone).toHaveBeenCalledTimes(1));
    expect(answer).toHaveBeenCalledWith("q1", "always", "Jam host.");
  });

  it("declines only with a reason, and shows what went wrong", async () => {
    const answer = vi
      .spyOn(api.admin, "answerNewAppRequest")
      .mockRejectedValueOnce(new ApiError(409, "conflict", "This request was already answered."))
      .mockResolvedValue(undefined);
    const onDone = show();
    const decline = screen.getByRole("button", { name: "Decline" }) as HTMLButtonElement;
    expect(decline.disabled).toBe(true);
    fireEvent.change(screen.getByRole("textbox", { name: "Your answer to the maker" }), { target: { value: "One at a time, please." } });
    expect(decline.disabled).toBe(false);
    fireEvent.click(decline);
    expect((await screen.findByRole("alert")).textContent).toBe("This request was already answered.");
    expect(onDone).not.toHaveBeenCalled();
    fireEvent.click(decline);
    await waitFor(() => expect(onDone).toHaveBeenCalledTimes(1));
    expect(answer).toHaveBeenLastCalledWith("q1", "no", "One at a time, please.");
  });
});

describe("New apps per maker", () => {
  const limit: AdminNewAppLimit = { days: 14, updated_at: "2026-12-28T10:00:00Z", requests: [], lifted: [] };
  const show = () =>
    render(
      <MemoryRouter>
        <NewAppLimitEditor />
      </MemoryRouter>,
    );

  it("shows the days and saves a new number", async () => {
    vi.spyOn(api.admin, "newAppLimit").mockResolvedValueOnce(limit).mockResolvedValue({ ...limit, days: 7 });
    const set = vi.spyOn(api.admin, "setNewAppLimit").mockResolvedValue({ ...limit, days: 7 });
    show();
    const field = (await screen.findByRole("spinbutton", { name: "Days between a maker's new apps" })) as HTMLInputElement;
    expect(field.value).toBe("14");
    expect(screen.getByText("(one every 14 days)")).toBeTruthy();
    expect(screen.getByRole("link", { name: "Review queue → New app requests" }).getAttribute("href")).toBe(
      "/admin?tab=queue&box=newapps",
    );
    const save = screen.getByRole("button", { name: "Save" }) as HTMLButtonElement;
    // Nothing changed yet.
    expect(save.disabled).toBe(true);
    fireEvent.change(field, { target: { value: "7" } });
    fireEvent.click(save);
    await waitFor(() => expect(screen.getByRole("status").textContent).toBe("Saved."));
    expect(set).toHaveBeenCalledWith(7);
    await screen.findByText("(one every 7 days)");
  });

  it("says no limit at 0, and puts a refused number's reason on the field", async () => {
    vi.spyOn(api.admin, "newAppLimit").mockResolvedValue({ ...limit, days: 0 });
    vi.spyOn(api.admin, "setNewAppLimit").mockRejectedValue(new ApiError(422, "invalid", "Choose 0 to 365 days.", "days"));
    show();
    const field = await screen.findByRole("spinbutton", { name: "Days between a maker's new apps" });
    expect(screen.getByText("(no limit)")).toBeTruthy();
    fireEvent.change(field, { target: { value: "400" } });
    fireEvent.submit(field.closest("form")!);
    const error = await screen.findByRole("alert");
    expect(error.textContent).toBe("Choose 0 to 365 days.");
    expect(field.getAttribute("aria-invalid")).toBe("true");
    expect(field.getAttribute("aria-describedby")).toContain(error.id);
  });

  it("lists the accounts with no wait, and puts it back for one", async () => {
    const lifted = [{ user_id: "u1", name: "Ada", since: "2026-12-20T10:00:00Z" }];
    const load = vi.spyOn(api.admin, "newAppLimit").mockResolvedValue({ ...limit, lifted });
    const set = vi.spyOn(api.admin, "setAccountNewAppLimit").mockResolvedValue(undefined);
    show();
    const list = await screen.findByRole("list", { name: "Accounts with no wait" });
    expect(within(list).getByRole("link", { name: "Ada" }).getAttribute("href")).toBe("/admin?tab=users&user=u1");
    expect(list.textContent).toContain(`since ${formatDate(lifted[0].since)}`);
    load.mockResolvedValue(limit);
    fireEvent.click(within(list).getByRole("button", { name: "Put the wait back for Ada" }));
    await screen.findByText("None. Staff lift the wait for an account when answering its request.");
    expect(set).toHaveBeenCalledWith("u1", "no", "");
  });
});
