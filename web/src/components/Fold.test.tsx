// SPDX-License-Identifier: AGPL-3.0-or-later
// A folded section (Fold.tsx): says how it stands while closed, and opens when the address leads to
// it, when something in it needs its maker, or for a link on the same page.
import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { Fold, openFold } from "./Fold";

afterEach(() => {
  cleanup();
  window.history.replaceState(null, "", "/");
});

const fold = (open?: boolean) => (
  <Fold id="badge" title="Rating badge" state="Off" open={open}>
    <p>inside</p>
  </Fold>
);
const details = () => screen.getByRole("region", { name: "Rating badge" }).querySelector("details")!;

describe("Fold", () => {
  it("starts closed, named by its heading, with how it stands beside it", () => {
    render(fold());
    expect(details().open).toBe(false);
    expect(details().querySelector("summary")!.textContent).toBe("Rating badgeOff");
  });

  it("starts open when the address leads to it", () => {
    window.history.replaceState(null, "", "/publish/pong/settings#badge");
    render(fold());
    expect(details().open).toBe(true);
  });

  it("opens when something in it needs its maker, also later, and for a link on the page", () => {
    const { rerender } = render(fold(false));
    rerender(fold(true));
    expect(details().open).toBe(true);
    cleanup();
    render(fold());
    openFold("badge");
    expect(details().open).toBe(true);
  });
});
