// SPDX-License-Identifier: AGPL-3.0-or-later
import { describe, expect, it } from "vitest";

import { describeWaiting, movedTo, stillWorks } from "./Manage";

describe("releases not published yet", () => {
  it("say where each one is and where it came from", () => {
    expect(describeWaiting({ status: "fetching", source: "slop_build" })).toBe("Checking files, from Slop Build");
    expect(describeWaiting({ status: "awaiting_review", source: "maker" })).toBe("On hold, submitted from your account");
    expect(describeWaiting({ status: "ready", source: "github_release" })).toBe("Passed, not published, picked up from GitHub");
  });

  it("a browser game's is its play address being checked", () => {
    expect(describeWaiting({ status: "fetching", source: "maker" }, true)).toBe("Checking the address, submitted from your account");
    expect(describeWaiting({ status: "awaiting_review", source: "maker" }, true)).toBe("On hold, submitted from your account");
  });
});

describe("links to the old Manage page's parts", () => {
  it("lead to where each part is now", () => {
    // Notifications already sent, and the site's older links, name these.
    expect(movedTo("pong", "#bug-reports")).toBe("/publish/pong/players#bug-reports");
    expect(movedTo("pong", "#donations")).toBe("/publish/pong#donations");
    expect(movedTo("pong", "#offers")).toBe("/publish/pong/settings#offers");
    expect(movedTo("pong", "")).toBeUndefined();
    expect(movedTo("pong", "#new-app-wait")).toBeUndefined();
  });
});

describe("a frozen app", () => {
  it("never says a browser game keeps playing once it has left the store", () => {
    expect(stillWorks(true, false)).toBe("Play keeps opening the published address.");
    expect(stillWorks(true, true)).toBe("Players can't open it from SLAPorSLOP while it's out of the store.");
    // Installed copies keep working in or out of the store.
    expect(stillWorks(false, false)).toBe("Copies people installed keep working.");
    expect(stillWorks(false, true)).toBe("Copies people installed keep working.");
  });
});
