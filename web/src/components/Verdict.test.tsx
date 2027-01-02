// SPDX-License-Identifier: AGPL-3.0-or-later
import { cleanup, render, screen } from "@testing-library/react";
import { MemoryRouter } from "react-router";
import { afterEach, describe, expect, it } from "vitest";

import type { AppSummary } from "../api";
import { AppTile, VerdictBadge, VerdictRibbon, verdictOf } from "./ui";

function tileApp(not_slop_percent: number | null, vote_count = 10): AppSummary {
  return {
    slug: "test-game",
    title: "Test Game",
    summary: "A test game.",
    kind: "game",
    stage: "released",
    min_age: 0,
    content_labels: [],
    players_now: null,
    tags: ["arcade"],
    thumbnail_url: null,
    icon_url: null,
    vote_count,
    not_slop_percent,
    made_with_people: false,
    interested: 0,
    branch_of: null,
    plays_in_browser: false,
    is_dead: false,
    stage_deadline: null,
    updated_at: "2027-01-01T00:00:00Z",
  };
}

describe("verdictOf", () => {
  it("awards SLAP at 80%+, SLOP below 20%, and nothing in between or without a rating", () => {
    expect(verdictOf(null)).toBeNull();
    expect(verdictOf(undefined)).toBeNull();
    expect(verdictOf(0)).toBe("slop");
    expect(verdictOf(19)).toBe("slop");
    expect(verdictOf(20)).toBeNull();
    expect(verdictOf(50)).toBeNull();
    expect(verdictOf(79)).toBeNull();
    expect(verdictOf(80)).toBe("slap");
    expect(verdictOf(100)).toBe("slap");
  });
});

describe("VerdictRibbon and VerdictBadge", () => {
  afterEach(cleanup);

  it("renders a diagonal SLAP corner ribbon on tiles at 80%+", () => {
    const { container } = render(
      <MemoryRouter>
        <AppTile app={tileApp(86)} />
      </MemoryRouter>,
    );
    const ribbon = container.querySelector(".tile-art .verdict-ribbon.slap");
    expect(ribbon?.textContent).toBe("SLAP");
  });

  it("renders a diagonal SLOP corner ribbon on tiles under 20%", () => {
    const { container } = render(
      <MemoryRouter>
        <AppTile app={tileApp(12)} />
      </MemoryRouter>,
    );
    const ribbon = container.querySelector(".tile-art .verdict-ribbon.slop");
    expect(ribbon?.textContent).toBe("SLOP");
  });

  it("omits the ribbon for mixed or unrated tiles", () => {
    for (const pct of [null, 20, 55, 79]) {
      const { container } = render(
        <MemoryRouter>
          <AppTile app={tileApp(pct)} />
        </MemoryRouter>,
      );
      expect(container.querySelector(".verdict-ribbon")).toBeNull();
      cleanup();
    }
  });

  it("renders inline VerdictBadge for earned labels only", () => {
    render(
      <>
        <VerdictBadge percent={80} />
        <VerdictBadge percent={19} />
        <VerdictBadge percent={50} />
        <VerdictRibbon percent={null} />
      </>,
    );
    expect(screen.getByText("SLAP").className).toContain("verdict-slap");
    expect(screen.getByText("SLOP").className).toContain("verdict-slop");
  });
});
