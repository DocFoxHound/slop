// SPDX-License-Identifier: AGPL-3.0-or-later
// The rating badge, on Manage (crates/slop-api/src/share.rs): a picture with the app's rating as it
// is now, for the maker's GitHub page or website, linking to the store page. Not for a private app
// or a dedicated server: neither has a rating.

import { isDesktop } from "../platform";
import { CopyLine, siteAddress } from "./CopyLine";

const ALT = "Rate me on SLAPorSLOP";

/** What the maker pastes: Markdown for a README, HTML for a website. */
export function badgeCode(site: string, slug: string): { markdown: string; html: string } {
  const image = `${site}/badge/${slug}.svg`;
  // "badge" is the tag these visits count under (campaigns.rs).
  const link = `${site}/app/${slug}?from=badge`;
  return {
    markdown: `[![${ALT}](${image})](${link})`,
    html: `<a href="${link}"><img src="${image}" alt="${ALT}" height="20"></a>`,
  };
}

export function RatingBadgePanel({ slug, inStore }: { slug: string; inStore: boolean }) {
  const code = badgeCode(siteAddress(), slug);
  return (
    <section className="panel panel-pad" aria-labelledby="rating-badge-title">
      <h2 id="rating-badge-title">Rating badge</h2>
      <p className="muted small">
        Put this on your GitHub page or website: it shows your rating as it is now, and opens your store page so players can
        rate you. It shows a percentage from 5 votes.
        {!inStore && " Until your app is in the store, it says so instead."}
      </p>
      {/* The desktop app's window only shows pictures from its own page. */}
      {!isDesktop && (
        <p>
          <img src={`/badge/${encodeURIComponent(slug)}.svg`} alt="Your badge now" height={20} />
        </p>
      )}
      <p className="small">
        <b>For a README on GitHub</b> (Markdown)
      </p>
      <CopyLine text={code.markdown} label="Copy the badge for GitHub" />
      <p className="small">
        <b>For a website</b> (HTML)
      </p>
      <CopyLine text={code.html} label="Copy the badge for a website" />
    </section>
  );
}
