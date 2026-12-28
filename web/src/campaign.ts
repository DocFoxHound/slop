// SPDX-License-Identifier: AGPL-3.0-or-later
// Links SLAPorSLOP hands out end in ?from=tag (crates/slop-api/src/campaigns.rs). Opening one adds
// one to that tag's count, and signing up while the page stays open keeps the tag with the new
// account. It's held in memory only: nothing is stored on the visitor's device, and it's taken out
// of the address so a link copied from here isn't counted as ours.

import { api } from "./api";

let tag: string | undefined;

/** Takes `?from=tag` out of the page's address and counts the visit. Once, before the router starts. */
export function takeCampaign() {
  const url = new URL(window.location.href);
  const from = url.searchParams.get("from");
  if (from === null) return;
  url.searchParams.delete("from");
  window.history.replaceState(window.history.state, "", url.pathname + url.search + url.hash);
  if (from.length > 40 || !/^[a-z0-9]+(-[a-z0-9]+)*$/.test(from)) return;
  tag = from;
  // Only a count: the page works the same without it.
  void api.campaignVisit(from).catch(() => undefined);
}

/** The tag of the link that opened this page, if it was one of ours. */
export function campaign(): string | undefined {
  return tag;
}
