import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { setLanguage } from "../i18n";
import { useStore } from "../state/store";
import { subscriptionsOverview } from "../test/subscriptions";
import { Overview } from "./Overview";

beforeEach(() => {
  useStore.setState({ subsCategory: null });
});

afterEach(() => {
  setLanguage("en");
});

describe("Overview", () => {
  it("shows the active count, the monthly and yearly cost and the twelve-month total as tiles", () => {
    render(<Overview overview={subscriptionsOverview({ active: 8, monthly: "€123.45", yearly: "€1,481.40", charged: "€1,300.00" })} />);

    const overview = within(screen.getByRole("region", { name: "Overview" }));
    for (const text of ["Active", "8", "Per month", "€123.45", "Per year", "€1,481.40", "Charged, last 12 months", "€1,300.00"]) expect(overview.getByText(text)).toBeTruthy();
  });

  it("labels the tiles in German when the language is German", () => {
    setLanguage("de");

    render(<Overview overview={subscriptionsOverview()} />);

    const overview = within(screen.getByRole("region", { name: "Übersicht" }));
    for (const text of ["Aktiv", "Pro Monat", "Pro Jahr", "Abgebucht, letzte 12 Monate"]) expect(overview.getByText(text)).toBeTruthy();
    expect(screen.getByRole("list", { name: "Abgebucht pro Monat" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Alle" })).toBeTruthy();
  });

  it("lists twelve months, each named with its label and amount", () => {
    const months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"].map((label, i) => ({ label, cents: i * 100, amount: `€${i}.00`, current: i === 11 }));

    render(<Overview overview={subscriptionsOverview({ months })} />);

    const items = within(screen.getByRole("list", { name: "Charged per month" })).getAllByRole("listitem");
    expect(items).toHaveLength(12);
    expect(screen.getByRole("listitem", { name: "Jan: €0.00" })).toBeTruthy();
    expect(screen.getByRole("listitem", { name: "Dec: €11.00" })).toBeTruthy();
  });

  it("shows months without any charge", () => {
    const months = [{ label: "Jan", cents: 0, amount: "€0.00", current: true }];

    render(<Overview overview={subscriptionsOverview({ months })} />);

    expect(screen.getByRole("listitem", { name: "Jan: €0.00" })).toBeTruthy();
  });

  describe("category chips", () => {
    it("press All by default and show each category with its monthly cost", () => {
      render(<Overview overview={subscriptionsOverview()} />);

      const chips = within(screen.getByRole("group", { name: "Categories" }));
      expect(chips.getByRole("button", { name: "All" }).getAttribute("aria-pressed")).toBe("true");
      expect(chips.getByRole("button", { name: /^Media/ }).getAttribute("aria-pressed")).toBe("false");
      expect(chips.getByText("€9.00")).toBeTruthy();
    });

    it("press the chosen category and release All", async () => {
      render(<Overview overview={subscriptionsOverview()} />);

      await userEvent.click(screen.getByRole("button", { name: /^Media/ }));

      expect(screen.getByRole("button", { name: /^Media/ }).getAttribute("aria-pressed")).toBe("true");
      expect(screen.getByRole("button", { name: "All" }).getAttribute("aria-pressed")).toBe("false");
      expect(useStore.getState().subsCategory).toBe("Media");
    });

    it("reset the category when All is chosen", async () => {
      useStore.setState({ subsCategory: "Media" });
      render(<Overview overview={subscriptionsOverview()} />);

      await userEvent.click(screen.getByRole("button", { name: "All" }));

      expect(screen.getByRole("button", { name: "All" }).getAttribute("aria-pressed")).toBe("true");
      expect(useStore.getState().subsCategory).toBeNull();
    });

    it("are hidden while no subscription has a category", () => {
      render(<Overview overview={subscriptionsOverview({ categories: [] })} />);

      expect(screen.queryByRole("group", { name: "Categories" })).toBeNull();
      expect(screen.queryByRole("button", { name: "All" })).toBeNull();
    });

    it("reset a stored category that is no longer among them", async () => {
      useStore.setState({ subsCategory: "Gone" });

      render(<Overview overview={subscriptionsOverview()} />);

      await waitFor(() => expect(useStore.getState().subsCategory).toBeNull());
      expect(screen.getByRole("button", { name: "All" }).getAttribute("aria-pressed")).toBe("true");
    });

    it("keep a stored category that is still among them", () => {
      useStore.setState({ subsCategory: "Media" });

      render(<Overview overview={subscriptionsOverview()} />);

      expect(screen.getByRole("button", { name: /^Media/ }).getAttribute("aria-pressed")).toBe("true");
      expect(useStore.getState().subsCategory).toBe("Media");
    });
  });
});
