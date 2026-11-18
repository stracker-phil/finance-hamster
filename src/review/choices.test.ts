import { describe, expect, it, vi } from "vitest";
import { planChanged } from "../test/subscriptions";
import { ACTIONS, reviewLine } from "../test/review";
import { lineChoices, planChoices, type Runs } from "./choices";

function runs(): Runs {
  return { decide: vi.fn(), setUp: vi.fn(), updatePlan: vi.fn(), notThis: vi.fn() };
}

type Picks = Parameters<typeof lineChoices>[2];
const NO_PICKS: Picks = { itemKey: null, itemLabel: undefined, linked: undefined, ruleTerm: null };
const choicesOf = (picks: Partial<Picks> = {}, r = runs(), line = reviewLine()) => lineChoices(line, ACTIONS, { ...NO_PICKS, ...picks }, r);

describe("lineChoices", () => {
  it("offers ANV, Subscription and Ignore under the keys A, S and I, named and hinted as Rust says", () => {
    const choices = choicesOf();

    expect(choices.map((c) => [c.key, c.label, c.hint, c.action])).toEqual([
      ["A", "ANV", "Counts for the tax year", "anv"],
      ["S", "Subscription", "Recurring payment", "subscription"],
      ["I", "Ignore", "Not relevant", "ignore"],
    ]);
  });

  it("takes names, hints and rule flags from the actions it is given", () => {
    const german = ACTIONS.map((a) => ({ ...a, label: `${a.label} de`, hint: `${a.hint} de`, makesRule: a.action === "subscription" }));

    const choices = lineChoices(reviewLine(), german, NO_PICKS, runs());

    expect(choices.map((c) => [c.label, c.hint, c.makesRule])).toEqual([
      ["ANV de", "Counts for the tax year de", false],
      ["Subscription de", "Recurring payment de", true],
      ["Ignore de", "Not relevant de", false],
    ]);
  });

  it("marks that Always can add a rule for ANV and Ignore but not for Subscription", () => {
    expect(choicesOf().map((c) => c.makesRule)).toEqual([true, false, true]);
  });

  it("marks only the suggested action as suggested", () => {
    const choices = choicesOf({}, runs(), reviewLine({ suggestion: "subscription" }));

    expect(choices.map((c) => !!c.suggested)).toEqual([false, true, false]);
  });

  it("suggests nothing for a line without a suggestion", () => {
    expect(choicesOf().some((c) => c.suggested)).toBe(false);
  });

  describe("ANV", () => {
    it("is blocked with Rust's message until an item is chosen", () => {
      const [anv] = choicesOf();

      expect(anv.blocked).toBe("Choose the item it counts as");
      expect(anv.confirm).toBe("Count as ANV");
    });

    it("names the chosen item in its outcome and is no longer blocked", () => {
      const [anv] = choicesOf({ itemKey: "kz-720", itemLabel: "KZ 720 · Professional literature" });

      expect(anv.blocked).toBeUndefined();
      expect(anv.outcome).toBe("It counts for KZ 720 · Professional literature in its tax year.");
    });

    it("decides ANV without a subscription when run", () => {
      const r = runs();
      const [anv] = choicesOf({ itemKey: "kz-720", itemLabel: "KZ 720" }, r);

      anv.run();

      expect(r.decide).toHaveBeenCalledWith("anv", null);
    });

    it("tells that the Always rule covers later statements too", () => {
      const [anv] = choicesOf({ itemKey: "kz-720", itemLabel: "KZ 720", ruleTerm: "EXAMPLEBOOKS" });

      expect(anv.outcome).toBe("It counts for KZ 720 in its tax year, and so will every line containing EXAMPLEBOOKS, also in future statements.");
    });

    it("is not blocked when Rust names nothing missing", () => {
      const open = ACTIONS.map((a) => (a.action === "anv" ? { ...a, missing: null } : a));

      const [anv] = lineChoices(reviewLine(), open, NO_PICKS, runs());

      expect(anv.blocked).toBeUndefined();
    });
  });

  describe("Subscription", () => {
    it("opens New Subscription from the line when no existing one is picked", () => {
      const r = runs();
      const [, subscription] = choicesOf({}, r);

      subscription.run();

      expect(subscription.confirm).toBe("Set Up Subscription…");
      expect(subscription.blocked).toBeUndefined();
      expect(r.setUp).toHaveBeenCalled();
      expect(r.decide).not.toHaveBeenCalled();
    });

    it("links to the picked subscription by id", () => {
      const r = runs();
      const [, subscription] = choicesOf({ linked: { id: "sub-7", name: "Lumen AI", letter: "L", tone: 1 } }, r);

      subscription.run();

      expect(subscription.confirm).toBe("Link to Lumen AI");
      expect(subscription.outcome).toBe("It becomes a charge of Lumen AI.");
      expect(r.decide).toHaveBeenCalledWith("subscription", "sub-7");
    });
  });

  describe("Ignore", () => {
    it("decides Ignore when run", () => {
      const r = runs();
      const [, , ignore] = choicesOf({}, r);

      ignore.run();

      expect(ignore.confirm).toBe("Ignore Line");
      expect(ignore.blocked).toBeUndefined();
      expect(r.decide).toHaveBeenCalledWith("ignore", null);
    });

    it("mentions the Always rule's term in its outcome", () => {
      const [, , ignore] = choicesOf({ ruleTerm: "EXAMPLEBOOKS" });

      expect(ignore.outcome).toBe("It stays in the statement and needs nothing more, and so will every line containing EXAMPLEBOOKS, also in future statements.");
    });

    it("says nothing about a rule when Always is off", () => {
      const [, , ignore] = choicesOf();

      expect(ignore.outcome).toBe("It stays in the statement and needs nothing more.");
    });
  });
});

describe("planChoices", () => {
  it("offers a new price, this once and No under the keys U, O and N, none with an action", () => {
    const choices = planChoices(planChanged(), runs());

    expect(choices.map((c) => [c.key, c.label, c.action])).toEqual([
      ["U", "Yes, new price", undefined],
      ["O", "Yes, this once", undefined],
      ["N", "No", undefined],
    ]);
  });

  it("names the plan, the new amount and the currency in the Update Plan outcome", () => {
    const [update] = planChoices(planChanged({ name: "Lumen AI", amount: "25.00", currency: "EUR" }), runs());

    expect(update.confirm).toBe("Update Plan…");
    expect(update.outcome).toContain("Change Plan for Lumen AI at 25.00 EUR");
  });

  it("opens Change Plan on U, links as a one-off to the subscription on O and asks the line normally on N", () => {
    const r = runs();
    const [update, once, no] = planChoices(planChanged({ subscriptionId: "sub-3" }), r);

    update.run();
    expect(r.updatePlan).toHaveBeenCalled();
    expect(r.decide).not.toHaveBeenCalled();

    once.run();
    expect(r.decide).toHaveBeenCalledWith("subscription", "sub-3");

    no.run();
    expect(r.notThis).toHaveBeenCalled();
  });

  it("names the subscription in the hint of No", () => {
    const [, , no] = planChoices(planChanged({ name: "Lumen AI" }), runs());

    expect(no.hint).toBe("Not Lumen AI");
    expect(no.confirm).toBe("Not This Subscription");
  });
});
