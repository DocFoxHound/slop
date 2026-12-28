// SPDX-License-Identifier: AGPL-3.0-or-later
// Links SLAPorSLOP hands out: the tag is counted, kept for signing up, and taken out of the address.
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { api } from "./api";

beforeEach(() => vi.resetModules());
afterEach(() => {
  vi.restoreAllMocks();
  window.history.replaceState(null, "", "/");
});

async function open(address: string) {
  window.history.replaceState({ key: "a" }, "", address);
  const { api } = await import("./api");
  const visit = vi.spyOn(api, "campaignVisit").mockResolvedValue(undefined);
  const { campaign, takeCampaign } = await import("./campaign");
  takeCampaign();
  return { visit, tag: campaign(), address: window.location.pathname + window.location.search + window.location.hash };
}

describe("a link we handed out", () => {
  it("counts the visit and leaves the address without the tag", async () => {
    const opened = await open("/jams/tiny?sort=new&from=reddit-launch#rules");
    expect(opened.visit).toHaveBeenCalledExactlyOnceWith("reddit-launch");
    expect(opened.tag).toBe("reddit-launch");
    expect(opened.address).toBe("/jams/tiny?sort=new#rules");
    expect(window.history.state).toEqual({ key: "a" });
    expect(document.cookie).toBe("");
    expect(window.localStorage.length).toBe(0);
  });

  it("ignores what isn't a tag, and any other page", async () => {
    const odd = await open("/?from=<b>Hi</b>");
    expect(odd.visit).not.toHaveBeenCalled();
    expect(odd.tag).toBeUndefined();
    expect(odd.address).toBe("/");
    vi.resetModules();
    const long = await open(`/?from=${"a".repeat(41)}`);
    expect(long.tag).toBeUndefined();
    vi.resetModules();
    const plain = await open("/search?q=fox");
    expect(plain.visit).not.toHaveBeenCalled();
    expect(plain.address).toBe("/search?q=fox");
  });

  it("goes along to signing in", () => {
    expect(api.signInUrl("github", "/publish", "badge")).toBe("/v1/auth/github/start?return_to=%2Fpublish&from=badge");
    expect(api.signInUrl("github", "/publish")).toBe("/v1/auth/github/start?return_to=%2Fpublish");
  });
});
