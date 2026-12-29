// SPDX-License-Identifier: AGPL-3.0-or-later
// A section of a maker's page that folds away: its heading and, beside it, how it stands now
// ("On", "2 waiting"), so a page of settings reads as a short list and each opens in place. It
// starts open when the address leads to it (#id), or when the page says so (something in it needs
// its maker), and opens by itself if that comes later.

import { useEffect, useId, useState, type ReactNode } from "react";

export function Fold({
  id,
  title,
  state,
  open: wanted = false,
  className = "",
  busy,
  children,
}: {
  id?: string;
  title: ReactNode;
  /** How it stands now, in a few words, shown while it's folded too. */
  state?: ReactNode;
  open?: boolean;
  className?: string;
  /** Something in it is being saved. */
  busy?: boolean;
  children: ReactNode;
}) {
  const titleId = useId();
  const [open, setOpen] = useState(() => wanted || Boolean(id && window.location.hash === `#${id}`));
  useEffect(() => {
    if (wanted) setOpen(true);
  }, [wanted]);
  return (
    <section id={id} className={`panel fold ${className}`.trim()} aria-labelledby={titleId} aria-busy={busy}>
      <details open={open} onToggle={(e) => e.target === e.currentTarget && setOpen(e.currentTarget.open)}>
        <summary>
          <h2 id={titleId}>{title}</h2>
          {state && <span className="fold-state small">{state}</span>}
        </summary>
        <div className="fold-body">{children}</div>
      </details>
    </section>
  );
}

/** Opens the folded section with this id, for a link to it on the same page. */
export function openFold(id: string) {
  const fold = document.getElementById(id)?.querySelector("details");
  if (fold) fold.open = true;
}

/** Fine print that's there for whoever wants it: how something is counted, what a check does. */
export function Explain({ summary, children }: { summary: string; children: ReactNode }) {
  return (
    <details className="explain small">
      <summary>{summary}</summary>
      <div className="muted">{children}</div>
    </details>
  );
}
