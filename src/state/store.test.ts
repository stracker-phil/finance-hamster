import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { HOME, sidebarKey, type Route } from "./route";
import { leaveTarget, useStore, type AppStore } from "./store";

const subscriptions: Route = { page: "subscriptions" };
const statements: Route = { page: "statements" };

beforeEach(() => {
  useStore.setState({ route: HOME, back: [], forward: [], filter: "", scroll: 0, focusRow: null, toasts: [], confirmation: null, documentsTab: "invoices", statementsYear: null, endedOpen: false });
  useStore.getState().noteScroll(0);
});

afterEach(() => {
  document.body.innerHTML = "";
});

describe("navigation", () => {
  it("pushes the current visit to back, clears forward and starts the new page without filter or scroll", () => {
    useStore.setState({ filter: "rent", scroll: 40, forward: [{ route: statements, filter: "", scroll: 0 }] });
    useStore.getState().noteScroll(120);

    useStore.getState().navigate(subscriptions);

    const s = useStore.getState();
    expect(s.route).toEqual(subscriptions);
    expect(s.back).toEqual([{ route: HOME, filter: "rent", scroll: 120, focus: null }]);
    expect(s.forward).toEqual([]);
    expect(s.filter).toBe("");
    expect(s.scroll).toBe(0);
  });

  it("does nothing when navigating to the current route", () => {
    useStore.setState({ filter: "rent" });

    useStore.getState().navigate({ page: "today" });

    const s = useStore.getState();
    expect(s.back).toEqual([]);
    expect(s.filter).toBe("rent");
  });

  it("goes back and forward between visited routes", () => {
    useStore.getState().navigate(subscriptions);
    useStore.getState().navigate(statements);

    useStore.getState().goBack();
    expect(useStore.getState().route).toEqual(subscriptions);
    expect(useStore.getState().forward.map((v) => v.route)).toEqual([statements]);

    useStore.getState().goBack();
    expect(useStore.getState().route).toEqual(HOME);

    useStore.getState().goForward();
    expect(useStore.getState().route).toEqual(subscriptions);
    expect(useStore.getState().back.map((v) => v.route)).toEqual([HOME]);
  });

  it("keeps the route when there is no history to go back or forward to", () => {
    useStore.getState().goBack();
    useStore.getState().goForward();

    expect(useStore.getState().route).toEqual(HOME);
  });

  it("restores the filter and scroll a page was left with when going back", () => {
    useStore.getState().setFilter("rent");
    useStore.getState().noteScroll(300);
    useStore.getState().navigate(subscriptions);

    useStore.getState().goBack();

    const s = useStore.getState();
    expect(s.route).toEqual(HOME);
    expect(s.filter).toBe("rent");
    expect(s.scroll).toBe(300);
  });

  it("restores the filter and scroll of the page left by going back when going forward", () => {
    useStore.getState().navigate(subscriptions);
    useStore.getState().setFilter("netflix");
    useStore.getState().noteScroll(75);
    useStore.getState().goBack();

    useStore.getState().goForward();

    const s = useStore.getState();
    expect(s.route).toEqual(subscriptions);
    expect(s.filter).toBe("netflix");
    expect(s.scroll).toBe(75);
  });

  it("keeps each page's own position across several steps back", () => {
    useStore.getState().setFilter("a");
    useStore.getState().noteScroll(10);
    useStore.getState().navigate(subscriptions);
    useStore.getState().setFilter("b");
    useStore.getState().noteScroll(20);
    useStore.getState().navigate(statements);

    useStore.getState().goBack();
    expect(useStore.getState()).toMatchObject({ route: subscriptions, filter: "b", scroll: 20 });

    useStore.getState().goBack();
    expect(useStore.getState()).toMatchObject({ route: HOME, filter: "a", scroll: 10 });
  });

  it("remembers the scroll of the page it goes back from, without needing a new note", () => {
    useStore.getState().navigate(subscriptions);
    useStore.getState().noteScroll(55);
    useStore.getState().goBack();
    useStore.getState().goForward();
    useStore.getState().goBack();

    expect(useStore.getState().route).toEqual(HOME);
    useStore.getState().goForward();

    expect(useStore.getState().scroll).toBe(55);
  });

  it("starts a newly visited page with an empty filter and scroll 0", () => {
    useStore.getState().setFilter("rent");
    useStore.getState().noteScroll(300);

    useStore.getState().navigate(subscriptions);

    expect(useStore.getState().filter).toBe("");
    expect(useStore.getState().scroll).toBe(0);
    useStore.getState().navigate(statements);
    useStore.getState().goBack();
    expect(useStore.getState().scroll).toBe(0);
  });
});

describe("leave", () => {
  const payslip: Route = { page: "payslip", payslipId: "ps-1", year: 2026 };
  const documents: Route = { page: "documents" };
  const payslipsTab: Route = { page: "documents", tab: "payslips" };

  it("goes back to the previous visit with its filter and scroll", () => {
    useStore.getState().navigate(documents);
    useStore.getState().setFilter("jan");
    useStore.getState().noteScroll(420);
    useStore.getState().navigate(payslip);

    const left = useStore.getState().leave();

    expect(left).toBe(true);
    expect(useStore.getState()).toMatchObject({ route: documents, filter: "jan", scroll: 420 });
    expect(useStore.getState().forward.map((v) => v.route)).toEqual([payslip]);
  });

  it("goes to the parent page when there is no history", () => {
    useStore.setState({ route: payslip });

    const left = useStore.getState().leave();

    expect(left).toBe(true);
    expect(useStore.getState().route).toEqual(payslipsTab);
  });

  it("returns false and changes nothing on a sidebar page", () => {
    useStore.getState().navigate(subscriptions);
    useStore.getState().setFilter("rent");
    const before = useStore.getState();

    const left = useStore.getState().leave();

    expect(left).toBe(false);
    expect(useStore.getState()).toMatchObject({ route: subscriptions, filter: "rent", back: before.back, forward: before.forward });
  });

  it("with forget leaves the same way but keeps the left page out of forward", () => {
    useStore.getState().navigate(documents);
    useStore.getState().setFilter("jan");
    useStore.getState().noteScroll(420);
    useStore.getState().navigate(payslip);

    useStore.getState().leave({ forget: true });

    expect(useStore.getState()).toMatchObject({ route: documents, filter: "jan", scroll: 420, forward: [] });
  });

  it("with forget and no history keeps the left page out of back", () => {
    useStore.setState({ route: payslip });

    useStore.getState().leave({ forget: true });

    expect(useStore.getState()).toMatchObject({ route: payslipsTab, back: [] });
  });

  describe("leaveTarget", () => {
    it("is the previous visit's route when there is one", () => {
      expect(leaveTarget({ route: payslip, back: [{ route: { page: "year", year: 2026 }, filter: "", scroll: 0 }] })).toEqual({ page: "year", year: 2026 });
    });

    it("is the parent page without history", () => {
      expect(leaveTarget({ route: payslip, back: [] })).toEqual(payslipsTab);
    });

    it("is null on a sidebar page, whatever the history", () => {
      expect(leaveTarget({ route: subscriptions, back: [{ route: HOME, filter: "", scroll: 0 }] })).toBeNull();
    });
  });
});

describe("replaceRoute", () => {
  it("changes the route and keeps history and filter", () => {
    useStore.getState().navigate(subscriptions);
    useStore.getState().navigate({ page: "documents", tab: "invoices" });
    useStore.getState().goBack();
    useStore.getState().setFilter("rent");
    const { back, forward } = useStore.getState();

    useStore.getState().replaceRoute({ page: "subscriptions", subscriptionId: "sub-1" });

    expect(useStore.getState()).toMatchObject({ route: { page: "subscriptions", subscriptionId: "sub-1" }, filter: "rent", back, forward });
  });

  it("keeps the scroll unless it is asked to start at the top", () => {
    useStore.getState().navigate(subscriptions);
    useStore.getState().noteScroll(300);

    useStore.getState().replaceRoute({ page: "subscriptions", subscriptionId: "sub-1" });

    expect(useStore.getState().scroll).toBe(300);
  });

  describe("at the top", () => {
    const invoices: Route = { page: "documents", tab: "invoices" };
    const payslips: Route = { page: "documents", tab: "payslips" };

    beforeEach(() => {
      useStore.getState().navigate(subscriptions);
      useStore.getState().navigate(invoices);
      useStore.getState().setFilter("rent");
      useStore.getState().noteScroll(300);
    });

    it("shows the tab with the filter kept, no new Back step and the scroll at 0", () => {
      const { back } = useStore.getState();

      useStore.getState().replaceRoute(payslips, { top: true });

      expect(useStore.getState()).toMatchObject({ route: payslips, filter: "rent", scroll: 0, documentsTab: "payslips", back });
    });

    it("lets Back from a later page return to the new tab", () => {
      useStore.getState().replaceRoute(payslips, { top: true });
      useStore.getState().navigate({ page: "payslip", payslipId: "ps-1", year: 2026 });

      useStore.getState().goBack();

      expect(useStore.getState()).toMatchObject({ route: payslips, filter: "rent", scroll: 0 });
    });

    it("adds no Back step, so Back goes to the page before Documents", () => {
      useStore.getState().replaceRoute(payslips, { top: true });

      useStore.getState().goBack();

      expect(useStore.getState().route).toEqual(subscriptions);
    });
  });
});

describe("a sidebar page asked for without a tab or year", () => {
  const remembering: [string, Partial<AppStore>, Route, Route][] = [
    ["Documents", { documentsTab: "payslips" }, { page: "documents" }, { page: "documents", tab: "payslips" }],
    ["Accounts", { statementsYear: 2024 }, { page: "statements" }, { page: "statements", year: 2024 }],
  ];

  it.each(remembering)("shows the remembered one for %s", (_name, remembered, asked, shown) => {
    useStore.setState(remembered);

    useStore.getState().navigate(asked);

    expect(useStore.getState().route).toEqual(shown);
  });

  it.each(remembering)("changes nothing when %s is asked for again", (_name, remembered, asked, shown) => {
    useStore.setState(remembered);
    useStore.getState().navigate(subscriptions);
    useStore.getState().navigate(asked);
    useStore.getState().setFilter("rent");
    useStore.getState().noteScroll(90);
    const before = useStore.getState();

    useStore.getState().navigate(asked);

    const after = useStore.getState();
    expect(after.route).toEqual(shown);
    expect(after.back).toEqual(before.back);
    expect(after.forward).toEqual(before.forward);
    expect(after.filter).toBe("rent");
    expect(after.scroll).toBe(before.scroll);
  });

  it("shows another tab when it is named, and then remembers it", () => {
    useStore.setState({ documentsTab: "payslips" });

    useStore.getState().navigate({ page: "documents", tab: "other" });
    useStore.getState().navigate(subscriptions);
    useStore.getState().navigate({ page: "documents" });

    expect(useStore.getState().route).toEqual({ page: "documents", tab: "other" });
  });
});

describe("the subscriptions page with a panel open", () => {
  it("is shown without the panel when asked for again, keeping history, filter and scroll", () => {
    useStore.getState().navigate({ page: "subscriptions", subscriptionId: "sub-1" });
    useStore.getState().setFilter("lumen");
    useStore.getState().noteScroll(140);
    const { back } = useStore.getState();

    useStore.getState().navigate(subscriptions);

    expect(useStore.getState()).toMatchObject({ route: subscriptions, back, filter: "lumen", scroll: 140 });
    expect(useStore.getState().route).not.toHaveProperty("subscriptionId");
  });
});

describe("the tax year's chosen list", () => {
  const months: Route = { page: "year", year: 2026, view: "months" };
  const invoice: Route = { page: "document", documentId: "doc-1", year: 2026 };

  it.each<[string, Route]>([
    ["with the same view", months],
    ["without a view", { page: "year", year: 2026 }],
  ])("is a no-op when the same year is asked for %s", (_name, asked) => {
    useStore.setState({ route: months, filter: "rent" });

    useStore.getState().navigate(asked);

    expect(useStore.getState()).toMatchObject({ route: months, back: [], filter: "rent" });
  });

  it("is dropped when another year is asked for", () => {
    useStore.setState({ route: months });

    useStore.getState().navigate({ page: "year", year: 2025 });

    expect(useStore.getState().route).toEqual({ page: "year", year: 2025 });
  });

  it("is chosen by replacing the route, with no Back step", () => {
    useStore.getState().navigate({ page: "year", year: 2026 });

    useStore.getState().replaceRoute(months);

    expect(useStore.getState().route).toEqual(months);
    expect(useStore.getState().back.map((v) => v.route)).toEqual([HOME]);
  });

  it("is still shown after leaving the year for a document and coming Back", () => {
    useStore.getState().navigate({ page: "year", year: 2026 });
    useStore.getState().replaceRoute(months);
    useStore.getState().navigate(invoice);

    useStore.getState().goBack();

    expect(useStore.getState().route).toEqual(months);
  });
});

describe("the focused row", () => {
  const showRows = () => {
    document.body.innerHTML = `<section class="page"><button data-row="row-2">Second</button></section><button data-row="outside">Outside</button>`;
    return (id: string) => document.querySelector<HTMLElement>(`[data-row="${id}"]`)!.focus();
  };

  it("is brought back with the visit it was left with, on Back", () => {
    const focus = showRows();
    focus("row-2");
    useStore.getState().navigate(subscriptions);
    expect(useStore.getState().focusRow).toBeNull();

    useStore.getState().goBack();

    expect(useStore.getState().focusRow).toBe("row-2");
  });

  it("is brought back on Forward as well", () => {
    useStore.getState().navigate(subscriptions);
    const focus = showRows();
    focus("row-2");
    useStore.getState().goBack();

    useStore.getState().goForward();

    expect(useStore.getState().focusRow).toBe("row-2");
  });

  it("is none when the focus was outside the page", () => {
    const focus = showRows();
    focus("outside");
    useStore.getState().navigate(subscriptions);

    useStore.getState().goBack();

    expect(useStore.getState().focusRow).toBeNull();
  });
});

describe("remembered tab and year", () => {
  const payslips: Route = { page: "documents", tab: "payslips" };
  const year2024: Route = { page: "statements", year: 2024 };

  const ways: [string, (route: Route) => void][] = [
    ["navigate", (route) => useStore.getState().navigate(route)],
    ["replaceRoute", (route) => useStore.getState().replaceRoute(route)],
    [
      "goBack",
      (route) => {
        useStore.setState({ back: [{ route, filter: "", scroll: 0 }] });
        useStore.getState().goBack();
      },
    ],
    [
      "goForward",
      (route) => {
        useStore.setState({ forward: [{ route, filter: "", scroll: 0 }] });
        useStore.getState().goForward();
      },
    ],
  ];

  beforeEach(() => {
    useStore.setState({ documentsTab: "invoices", statementsYear: null });
  });

  it.each(ways)("remembers the Documents tab shown through %s", (_name, show) => {
    show(payslips);

    expect(useStore.getState().documentsTab).toBe("payslips");
  });

  it.each(ways)("remembers the Accounts year shown through %s", (_name, show) => {
    show(year2024);

    expect(useStore.getState().statementsYear).toBe(2024);
  });

  it("keeps what was remembered when a page is shown without a tab or year", () => {
    useStore.getState().navigate(payslips);
    useStore.getState().navigate(year2024);

    useStore.getState().navigate({ page: "documents" });
    useStore.getState().navigate({ page: "statements" });

    expect(useStore.getState()).toMatchObject({ documentsTab: "payslips", statementsYear: 2024 });
  });
});

describe("sidebarKey", () => {
  it.each<[Route, string]>([
    [{ page: "today" }, "today"],
    [{ page: "subscriptions" }, "subscriptions"],
    [{ page: "statements" }, "statements"],
    [{ page: "documents" }, "documents"],
    [{ page: "review" }, "statements"],
    [{ page: "account", accountId: "a1" }, "statements"],
    [{ page: "document", documentId: "d1", year: null }, "documents"],
    [{ page: "document", documentId: "d1", year: 2025 }, "year:2025"],
    [{ page: "log", year: 2025 }, "year:2025"],
    [{ page: "archive", year: 2024 }, "year:2024"],
    [{ page: "year", year: 2023 }, "year:2023"],
  ])("maps %j to %s", (route, key) => {
    expect(sidebarKey(route)).toBe(key);
  });
});

describe("palette", () => {
  beforeEach(() => {
    useStore.setState({ paletteOpen: false, paletteQuery: "" });
  });

  it("opens with the text it searches everywhere for", () => {
    useStore.getState().searchEverywhere("pixelforge");

    expect(useStore.getState().paletteOpen).toBe(true);
    expect(useStore.getState().paletteQuery).toBe("pixelforge");
  });

  it("forgets the text when it closes", () => {
    useStore.getState().searchEverywhere("pixelforge");

    useStore.getState().setPaletteOpen(false);

    expect(useStore.getState().paletteOpen).toBe(false);
    expect(useStore.getState().paletteQuery).toBe("");
  });

  it("opens empty when opened directly", () => {
    useStore.getState().setPaletteOpen(true);

    expect(useStore.getState().paletteOpen).toBe(true);
    expect(useStore.getState().paletteQuery).toBe("");
  });
});

describe("toasts", () => {
  it("collapses an identical consecutive message into a count of 2", () => {
    useStore.getState().showToast("error", "Disk full");
    useStore.getState().showToast("error", "Disk full");

    const { toasts } = useStore.getState();
    expect(toasts).toHaveLength(1);
    expect(toasts[0].count).toBe(2);
  });

  it("keeps a different message and a toast with an action as separate toasts", () => {
    useStore.getState().showToast("error", "Disk full");
    useStore.getState().showToast("error", "Disk full", { label: "Retry", run: () => {} });
    useStore.getState().showToast("error", "Other");

    expect(useStore.getState().toasts.map((t) => t.message)).toEqual(["Disk full", "Disk full", "Other"]);
  });

  it("removes a dismissed toast", () => {
    useStore.getState().showToast("info", "One");
    useStore.getState().showToast("info", "Two");
    const [one] = useStore.getState().toasts;

    useStore.getState().dismissToast(one.id);

    expect(useStore.getState().toasts.map((t) => t.message)).toEqual(["Two"]);
  });
});

describe("leaveProfile", () => {
  const preview = { title: "preview" } as never;

  it("goes back to Today with no history, no filter and nothing open", () => {
    useStore.getState().navigate(subscriptions);
    useStore.getState().navigate(statements);
    useStore.getState().goBack();
    useStore.getState().noteScroll(200);
    useStore.setState({
      filter: "rent",
      scroll: 200,
      paletteOpen: true,
      paletteQuery: "pixelforge",
      importPreview: preview,
      addPreview: preview,
      addOnAdded: () => {},
      addKind: "payslip",
      documentsTab: "payslips",
      statementsYear: 2024,
      endedOpen: true,
      toasts: [{ id: 1, kind: "info", message: "Added Demo Cloud Ltd", count: 1 }],
      subscriptionSheet: { kind: "edit", id: "s1", form: {} as never },
      menu: { id: 1, entries: [], at: { x: 0, y: 0 }, label: "Menu", opener: null },
    });

    useStore.getState().leaveProfile();

    const s = useStore.getState();
    expect(s.route).toEqual(HOME);
    expect(s.back).toEqual([]);
    expect(s.forward).toEqual([]);
    expect(s.filter).toBe("");
    expect(s.scroll).toBe(0);
    expect(s.paletteOpen).toBe(false);
    expect(s.paletteQuery).toBe("");
    expect(s.importPreview).toBeNull();
    expect(s.addPreview).toBeNull();
    expect(s.addOnAdded).toBeNull();
    expect(s.addKind).toBe("invoice");
    expect(s.documentsTab).toBe("invoices");
    expect(s.statementsYear).toBeNull();
    expect(s.endedOpen).toBe(false);
    expect(s.toasts).toEqual([]);
    expect(s.subscriptionSheet).toBeNull();
    expect(s.menu).toBeNull();
  });

  it("answers an open question false and closes it", async () => {
    const answer = useStore.getState().confirm({ title: "Delete?", text: "Gone.", action: "Delete" });

    useStore.getState().leaveProfile();

    expect(await answer).toBe(false);
    expect(useStore.getState().confirmation).toBeNull();
  });

  it("works when nothing is open", () => {
    useStore.getState().leaveProfile();

    expect(useStore.getState().route).toEqual(HOME);
  });
});

describe("confirm", () => {
  const question = { title: "Delete?", text: "Gone.", action: "Delete" };

  it("resolves true when confirmed", async () => {
    const answer = useStore.getState().confirm(question);

    useStore.getState().confirmation?.answer(true);

    expect(await answer).toBe(true);
    expect(useStore.getState().confirmation).toBeNull();
  });

  it("resolves false when declined", async () => {
    const answer = useStore.getState().confirm(question);

    useStore.getState().confirmation?.answer(false);

    expect(await answer).toBe(false);
  });

  it("answers the first question false when a second one is asked", async () => {
    const first = useStore.getState().confirm(question);
    const second = useStore.getState().confirm({ ...question, title: "Other?" });

    expect(await first).toBe(false);
    expect(useStore.getState().confirmation?.title).toBe("Other?");
    useStore.getState().confirmation?.answer(true);
    expect(await second).toBe(true);
  });
});
