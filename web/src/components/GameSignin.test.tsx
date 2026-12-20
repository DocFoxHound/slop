// SPDX-License-Identifier: AGPL-3.0-or-later
// Sign in with SLAPorSLOP for games (crates/slop-api/src/game_signin.rs): the question before a
// launch, the account page's list, the maker's panel and the browser's page.
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { MemoryRouter, Route, Routes } from "react-router";
import { afterEach, describe, expect, it, vi } from "vitest";

import { api, ApiError, type GameSigninSettings } from "../api";
import { GameSignin } from "../pages/GameSignin";
import { GameSigninAsk, MyGameSignins } from "./GameSigninAsk";
import { GameSigninPanel, parseReturns } from "./GameSigninPanel";

vi.mock("../session", () => ({ useSession: () => ({ me: { id: "01a1f6ac-11dc-77c1-8e41-c615060db719", display_name: "Pat" } }) }));

const OFF: GameSigninSettings = {
  on: false,
  client_id: null,
  secret_hint: null,
  secret_made_at: null,
  return_addresses: [],
  last_used_at: null,
  players: 0,
  issuer: "https://slaporslop.games/v1/game-signin",
};
const ON: GameSigninSettings = {
  ...OFF,
  on: true,
  client_id: "slopgame_abc",
  secret_hint: "wxyz",
  secret_made_at: "2026-12-20T03:00:00Z",
};

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

describe("asking before a launch", () => {
  it("says what the game gets and never gets, and launches after either answer", async () => {
    const answer = vi.spyOn(api.gameSignin, "answer").mockResolvedValue({ offered: true, answer: "allowed" });
    const onAnswered = vi.fn();
    render(<GameSigninAsk slug="quest" title="Quest" who="Pat" onAnswered={onAnswered} onCancel={vi.fn()} />);
    const dialog = screen.getByRole("dialog", { name: "Sign in to Quest" });
    expect(dialog.textContent).toContain("as Pat");
    expect(dialog.textContent).toContain("Never your email");
    fireEvent.click(screen.getByRole("button", { name: "Sign me in and play" }));
    await vi.waitFor(() => expect(onAnswered).toHaveBeenCalledTimes(1));
    expect(answer).toHaveBeenCalledWith("quest", true);
    // The launch closes it; asked again (another game), a no launches too.
    cleanup();
    render(<GameSigninAsk slug="quest" title="Quest" who="Pat" onAnswered={onAnswered} onCancel={vi.fn()} />);
    fireEvent.click(screen.getByRole("button", { name: "Play without" }));
    await vi.waitFor(() => expect(onAnswered).toHaveBeenCalledTimes(2));
    expect(answer).toHaveBeenLastCalledWith("quest", false);
  });

  it("stays, with the reason, when the answer isn't saved", async () => {
    vi.spyOn(api.gameSignin, "answer").mockRejectedValue(new ApiError(409, "conflict", "this game doesn't sign players in with SLAPorSLOP"));
    const onAnswered = vi.fn();
    const onCancel = vi.fn();
    render(<GameSigninAsk slug="quest" title="Quest" who="Pat" onAnswered={onAnswered} onCancel={onCancel} />);
    fireEvent.click(screen.getByRole("button", { name: "Sign me in and play" }));
    expect((await screen.findByRole("alert")).textContent).toBe("this game doesn't sign players in with SLAPorSLOP");
    expect(onAnswered).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(onCancel).toHaveBeenCalled();
  });
});

describe("the account page's games", () => {
  it("lists answers with Stop and Allow", async () => {
    vi.spyOn(api.gameSignin, "mine").mockResolvedValue([
      { slug: "quest", title: "Quest", allowed: true, offered: true, answered_at: "2026-12-01T00:00:00Z", last_signin_at: "2026-12-19T00:00:00Z" },
      { slug: "saga", title: "Saga", allowed: false, offered: true, answered_at: "2026-12-01T00:00:00Z", last_signin_at: null },
      { slug: "gone", title: "Gone", allowed: false, offered: false, answered_at: "2026-12-01T00:00:00Z", last_signin_at: null },
    ]);
    const answer = vi.spyOn(api.gameSignin, "answer").mockResolvedValue({ offered: true, answer: "declined" });
    render(
      <MemoryRouter>
        <MyGameSignins />
      </MemoryRouter>,
    );
    fireEvent.click(await screen.findByRole("button", { name: "Stop Quest signing you in" }));
    await vi.waitFor(() => expect(answer).toHaveBeenCalledWith("quest", false));
    expect(screen.getByRole("button", { name: "Let Saga sign you in" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Let Gone sign you in" })).toBeNull();
    expect(screen.getByText(/sign-in is off for this game now/)).toBeTruthy();
  });

  it("shows nothing for a player who never answered", async () => {
    const mine = vi.spyOn(api.gameSignin, "mine").mockResolvedValue([]);
    const { container } = render(
      <MemoryRouter>
        <MyGameSignins />
      </MemoryRouter>,
    );
    await vi.waitFor(() => expect(mine).toHaveBeenCalled());
    expect(container.textContent).toBe("");
  });
});

describe("the maker's panel", () => {
  it("turns on and shows the secret once", async () => {
    vi.spyOn(api.gameSignin, "settings").mockResolvedValue(OFF);
    vi.spyOn(api.gameSignin, "turnOn").mockResolvedValue({ ...ON, secret: "slopgs_secretwxyz" });
    const setReturns = vi.spyOn(api.gameSignin, "setReturns").mockResolvedValue({ ...ON, return_addresses: ["https://g.example/cb"] });
    render(
      <MemoryRouter>
        <GameSigninPanel slug="quest" />
      </MemoryRouter>,
    );
    fireEvent.click(await screen.findByRole("button", { name: "Turn on" }));
    await screen.findByText(/it isn't shown again/);
    expect(screen.getByText("slopgs_secretwxyz")).toBeTruthy();
    expect(screen.getByText("slopgame_abc")).toBeTruthy();
    // Saving addresses keeps the secret on screen until the maker leaves.
    fireEvent.change(screen.getByRole("textbox", { name: /Return addresses/ }), { target: { value: " https://g.example/cb \n\n" } });
    fireEvent.click(screen.getByRole("button", { name: "Save addresses" }));
    await screen.findByText("Saved.");
    expect(setReturns).toHaveBeenCalledWith("quest", ["https://g.example/cb"]);
    expect(screen.getByText("slopgs_secretwxyz")).toBeTruthy();
  });

  it("asks before a new secret or turning off", async () => {
    vi.spyOn(api.gameSignin, "settings").mockResolvedValue(ON);
    const off = vi.spyOn(api.gameSignin, "turnOff").mockResolvedValue(OFF);
    render(
      <MemoryRouter>
        <GameSigninPanel slug="quest" />
      </MemoryRouter>,
    );
    expect((await screen.findByText(/Ends in/)).textContent).toContain("…wxyz");
    fireEvent.click(screen.getByRole("button", { name: "Make a new secret" }));
    expect(screen.getByText(/stops working at once/)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    fireEvent.click(screen.getByRole("button", { name: "Turn off" }));
    fireEvent.click(screen.getAllByRole("button", { name: "Turn off" })[0]);
    await screen.findByRole("button", { name: "Turn on" });
    expect(off).toHaveBeenCalledWith("quest");
  });

  it("reads return addresses one a line", () => {
    expect(parseReturns(" https://a.example/cb \n\nhttp://127.0.0.1/cb\n")).toEqual(["https://a.example/cb", "http://127.0.0.1/cb"]);
  });
});

describe("the browser's page", () => {
  const page = (path: string) =>
    render(
      <MemoryRouter initialEntries={[path]}>
        <Routes>
          <Route path="/game-signin" element={<GameSignin />} />
          <Route path="/game-signin/:id" element={<GameSignin />} />
        </Routes>
      </MemoryRouter>,
    );

  it("shows the game, its maker and where the answer goes", async () => {
    vi.spyOn(api.gameSignin, "request").mockResolvedValue({
      slug: "quest",
      title: "Quest",
      maker: "Mo",
      redirect_kind: "web",
      redirect_host: "quest.example",
      answer: null,
      expires_at: "2026-12-20T04:00:00Z",
    });
    const allow = vi.spyOn(api.gameSignin, "allow").mockRejectedValue(new ApiError(404, "not_found", "not found"));
    page("/game-signin/r1");
    expect((await screen.findByRole("heading", { name: "Sign in to Quest?" })).textContent).toBe("Sign in to Quest?");
    expect(screen.getByText("quest.example")).toBeTruthy();
    expect(screen.getByText(/by Mo/)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Yes, sign me in" }));
    expect((await screen.findByRole("alert")).textContent).toBe("not found");
    expect(allow).toHaveBeenCalledWith("r1");
  });

  it("explains a problem without sending anything back", () => {
    page("/game-signin?problem=redirect");
    expect(screen.getByRole("heading", { name: "This sign-in can't go on" })).toBeTruthy();
  });
});
