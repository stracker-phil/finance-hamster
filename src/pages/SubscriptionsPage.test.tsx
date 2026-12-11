import { QueryClientProvider, type QueryClient } from "@tanstack/react-query";
import { installPageKeys, shownToasts } from "@burrow/ui";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import type { ReactElement } from "react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { createQueryClient } from "../queries/queryClient";
import { HOME } from "../state/route";
import { useStore } from "../state/store";
import { answerQuestion, mountConfirmHost, openQuestion } from "../test/confirm";
import { renderWithQuery } from "../test/renderWithQuery";
import { endedRow, subscriptionDetail, subscriptionForm, subscriptionGroup, subscriptionRow, subscriptionsView } from "../test/subscriptions";
import { SubscriptionsPage } from "./SubscriptionsPage";

const mocked = vi.mocked(api, true);

const rowButton = (name: RegExp) => screen.findByRole("button", { name });

const visit = { route: HOME, filter: "", scroll: 0 };

/** The page as the shell shows it: its selection is the route's. */
function Routed() {
  const route = useStore((s) => s.route);
  return <SubscriptionsPage selected={route.page === "subscriptions" ? (route.subscriptionId ?? null) : null} />;
}

beforeEach(() => {
  vi.clearAllMocks();
  useStore.setState({ route: { page: "subscriptions" }, back: [visit], forward: [], filter: "", subscriptionSheet: null, endedOpen: false, subsCategory: null });
  mocked.subscriptionsView.mockResolvedValue(subscriptionsView());
  mocked.subscriptionDetail.mockResolvedValue(subscriptionDetail());
  mocked.subscriptionSetEnded.mockResolvedValue("Resume Old Streaming");
  return installPageKeys();
});

describe("SubscriptionsPage", () => {
  describe("without any subscription", () => {
    beforeEach(() => {
      mocked.subscriptionsView.mockResolvedValue(subscriptionsView({ empty: true, groups: [] }));
    });

    it("says there are none and offers New Subscription", async () => {
      renderWithQuery(<SubscriptionsPage />);

      expect(await screen.findByText("No subscriptions")).toBeTruthy();
      expect(screen.getByText("Add one here, or choose Subscription for a line in Review.")).toBeTruthy();
      expect(screen.getByRole("button", { name: "New Subscription" })).toBeTruthy();
    });

    it("opens the New sheet with the form Rust starts when New Subscription is clicked", async () => {
      const form = subscriptionForm({ name: "", amount: "", matchText: "" });
      mocked.subscriptionNewForm.mockResolvedValue(form);
      renderWithQuery(<SubscriptionsPage />);

      await userEvent.click(await screen.findByRole("button", { name: "New Subscription" }));

      await waitFor(() => expect(useStore.getState().subscriptionSheet).toEqual({ kind: "new", form }));
    });
  });

  describe("the list", () => {
    beforeEach(() => {
      mocked.subscriptionsView.mockResolvedValue(
        subscriptionsView({
          groups: [
            subscriptionGroup({
              label: "Next 30 days",
              total: "€45.00",
              rows: [
                subscriptionRow({ anv: true, change: "€25.00 now" }),
                subscriptionRow({ id: "sub-2", name: "Pixel Cloud", letter: "P", interval: "Yearly", next: "2 Jan", amount: "€25.00" }),
              ],
            }),
            subscriptionGroup({ label: "Later", total: "€9.00", rows: [subscriptionRow({ id: "sub-3", name: "Daily Reader", letter: "D", amount: "€4.00" }), subscriptionRow({ id: "sub-4", name: "Night Radio", letter: "N", amount: "€5.00" })] }),
          ],
        }),
      );
    });

    it("shows the overview tiles above the list", async () => {
      renderWithQuery(<SubscriptionsPage />);

      const overview = within(await screen.findByRole("region", { name: "Overview" }));
      for (const text of ["Active", "1", "Per month", "Per year", "€240.00", "Charged, last 12 months"]) expect(overview.getAllByText(text).length).toBeGreaterThan(0);    });

    it("shows each group with its label and total", async () => {
      renderWithQuery(<SubscriptionsPage />);

      const group = within(await screen.findByRole("region", { name: "Next 30 days" }));
      expect(group.getByText("€45.00")).toBeTruthy();
      const later = within(screen.getByRole("region", { name: "Later" }));
      expect(later.getByText("€9.00")).toBeTruthy();
      expect(later.getByRole("button", { name: /Daily Reader/ })).toBeTruthy();
    });

    it("shows a row's letter, name, ANV pill, interval, change chip, next charge and amount", async () => {
      renderWithQuery(<SubscriptionsPage />);

      const lumen = within(await rowButton(/Lumen AI/));
      for (const text of ["L", "Lumen AI", "ANV", "Monthly", "€25.00 now", "15 Dec", "€20.00"]) expect(lumen.getByText(text)).toBeTruthy();
    });

    it("shows a row without ANV or change without a pill or chip", async () => {
      renderWithQuery(<SubscriptionsPage />);

      const pixel = within(await rowButton(/Pixel Cloud/));
      expect(pixel.queryByText("ANV")).toBeNull();
      expect(pixel.getByText("Yearly")).toBeTruthy();
    });
  });

  describe("selecting a row", () => {
    it("marks the row pressed and shows its panel", async () => {
      renderWithQuery(<Routed />);
      const row = await rowButton(/Lumen AI/);
      expect(row.getAttribute("aria-pressed")).toBe("false");

      await userEvent.click(row);

      expect(row.getAttribute("aria-pressed")).toBe("true");
      const panel = within(await screen.findByRole("complementary", { name: "Subscription" }));
      expect(await panel.findByText("Next charge 15 Dec")).toBeTruthy();
      expect(mocked.subscriptionDetail).toHaveBeenCalledWith("sub-1");
    });

    it("keeps the history and the filter when a row is clicked, as a choice within the page", async () => {
      useStore.setState({ filter: "lumen" });
      renderWithQuery(<Routed />);

      await userEvent.click(await rowButton(/Lumen AI/));

      await screen.findByRole("complementary", { name: "Subscription" });
      expect(useStore.getState().route).toEqual({ page: "subscriptions", subscriptionId: "sub-1" });
      expect(useStore.getState().back).toEqual([visit]);
      expect(useStore.getState().filter).toBe("lumen");
    });

    it("shows the panel of the subscription the route names, with its row pressed", async () => {
      renderWithQuery(<SubscriptionsPage selected="sub-1" />);

      const panel = within(await screen.findByRole("complementary", { name: "Subscription" }));
      expect(await panel.findByText("Next charge 15 Dec")).toBeTruthy();
      expect(mocked.subscriptionDetail).toHaveBeenCalledWith("sub-1");
      expect((await rowButton(/Lumen AI/)).getAttribute("aria-pressed")).toBe("true");
    });

    it("closes the panel on Escape, back on the plain page with the history kept", async () => {
      renderWithQuery(<Routed />);
      await userEvent.click(await rowButton(/Lumen AI/));
      await screen.findByRole("complementary", { name: "Subscription" });

      await userEvent.keyboard("{Escape}");

      expect(screen.queryByRole("complementary", { name: "Subscription" })).toBeNull();
      expect(screen.getByRole("button", { name: /Lumen AI/ }).getAttribute("aria-pressed")).toBe("false");
      expect(useStore.getState().route).toEqual({ page: "subscriptions" });
      expect(useStore.getState().back).toEqual([visit]);
    });

    it("closes the panel with its Close button, back on the plain page", async () => {
      renderWithQuery(<Routed />);
      await userEvent.click(await rowButton(/Lumen AI/));

      await userEvent.click(await screen.findByRole("button", { name: "Close (Esc)" }));

      expect(screen.queryByRole("complementary", { name: "Subscription" })).toBeNull();
      expect(useStore.getState().route).toEqual({ page: "subscriptions" });
    });

    it("leaves the route alone when Escape is pressed with no panel open", async () => {
      renderWithQuery(<Routed />);
      await rowButton(/Lumen AI/);

      await userEvent.keyboard("{Escape}");

      expect(useStore.getState().route).toEqual({ page: "subscriptions" });
    });
  });

  describe("ended subscriptions", () => {
    beforeEach(() => {
      mocked.subscriptionsView.mockResolvedValue(subscriptionsView({ ended: [endedRow()] }));
    });

    it("folds them away behind an Ended toggle with their count", async () => {
      renderWithQuery(<SubscriptionsPage />);

      const toggle = await screen.findByRole("button", { name: "Ended · 1" });
      expect(toggle.getAttribute("aria-expanded")).toBe("false");
      expect(screen.queryByText("Old Streaming")).toBeNull();
    });

    it("shows their rows with the end date when the toggle is opened, and folds them again", async () => {
      renderWithQuery(<SubscriptionsPage />);
      const toggle = await screen.findByRole("button", { name: "Ended · 1" });

      await userEvent.click(toggle);

      expect(toggle.getAttribute("aria-expanded")).toBe("true");
      expect(screen.getByText("Old Streaming")).toBeTruthy();
      expect(screen.getByText("Ended 31 Mar")).toBeTruthy();

      await userEvent.click(toggle);
      expect(screen.queryByText("Old Streaming")).toBeNull();
    });

    it("resumes an ended subscription with Resume", async () => {
      renderWithQuery(<SubscriptionsPage />);
      await userEvent.click(await screen.findByRole("button", { name: "Ended · 1" }));

      await userEvent.click(screen.getByRole("button", { name: "Resume" }));

      expect(mocked.subscriptionSetEnded).toHaveBeenCalledWith("sub-9", false);
      await waitFor(() => expect(shownToasts().at(-1)?.message).toBe("Resume Old Streaming"));
    });

    it("shows the panel of an ended subscription when its row is opened", async () => {
      mocked.subscriptionDetail.mockResolvedValue(subscriptionDetail({ id: "sub-9", name: "Old Streaming", next: null, ended: "Ended 31 Mar" }));
      renderWithQuery(<Routed />);
      await userEvent.click(await screen.findByRole("button", { name: "Ended · 1" }));

      await userEvent.click(screen.getByRole("button", { name: "Old Streaming" }));

      const panel = within(await screen.findByRole("complementary", { name: "Subscription" }));
      expect(await panel.findByText("Old Streaming")).toBeTruthy();
      expect(mocked.subscriptionDetail).toHaveBeenCalledWith("sub-9");
      expect(useStore.getState().route).toEqual({ page: "subscriptions", subscriptionId: "sub-9" });
      expect(useStore.getState().back).toEqual([visit]);
    });
  });

  describe("an ended subscription the route names", () => {
    beforeEach(() => {
      mocked.subscriptionsView.mockResolvedValue(subscriptionsView({ ended: [endedRow()] }));
      mocked.subscriptionDetail.mockResolvedValue(subscriptionDetail({ id: "sub-9", name: "Old Streaming", next: null, ended: "Ended 31 Mar" }));
      useStore.setState({ route: { page: "subscriptions", subscriptionId: "sub-9" } });
    });

    it("opens the Ended section to show its row", async () => {
      renderWithQuery(<Routed />);

      expect((await screen.findByRole("button", { name: "Ended · 1" })).getAttribute("aria-expanded")).toBe("true");
      expect(screen.getByRole("button", { name: "Old Streaming" })).toBeTruthy();
    });

    it("keeps the Ended section open after leaving the page and coming back", async () => {
      const { unmount } = renderWithQuery(<Routed />);
      await waitFor(() => expect(screen.getByRole("button", { name: "Ended · 1" }).getAttribute("aria-expanded")).toBe("true"));
      unmount();
      useStore.setState({ route: { page: "subscriptions" } });

      renderWithQuery(<Routed />);

      expect((await screen.findByRole("button", { name: "Ended · 1" })).getAttribute("aria-expanded")).toBe("true");
      expect(screen.getByRole("button", { name: "Old Streaming" })).toBeTruthy();
    });
  });

  describe("filtering", () => {
    it("asks for the subscriptions matching the header filter", async () => {
      useStore.setState({ filter: "lumen" });

      renderWithQuery(<SubscriptionsPage />);

      await waitFor(() => expect(mocked.subscriptionsView).toHaveBeenCalledWith("lumen", null));
    });

    it("asks for the subscriptions of a category when its chip is chosen, and shows all again with All", async () => {
      const pixel = subscriptionRow({ id: "sub-2", name: "Pixel Cloud", letter: "P" });
      mocked.subscriptionsView.mockImplementation(async (_query, category) =>
        category === "Media" ? subscriptionsView({ groups: [subscriptionGroup({ rows: [pixel] })] }) : subscriptionsView(),
      );
      renderWithQuery(<SubscriptionsPage />);

      await userEvent.click(await screen.findByRole("button", { name: /^Media/ }));

      await waitFor(() => expect(mocked.subscriptionsView).toHaveBeenLastCalledWith("", "Media"));
      expect(await screen.findByRole("button", { name: /Pixel Cloud/ })).toBeTruthy();
      expect(screen.queryByRole("button", { name: /Lumen AI/ })).toBeNull();
      expect(screen.getByRole("button", { name: /^Media/ }).getAttribute("aria-pressed")).toBe("true");
      expect(screen.getByRole("button", { name: "All" }).getAttribute("aria-pressed")).toBe("false");

      await userEvent.click(screen.getByRole("button", { name: "All" }));

      expect(await screen.findByRole("button", { name: /Lumen AI/ })).toBeTruthy();
      expect(screen.getByRole("button", { name: "All" }).getAttribute("aria-pressed")).toBe("true");
      expect(screen.getByRole("button", { name: /^Media/ }).getAttribute("aria-pressed")).toBe("false");
    });

    it("says that nothing matches when the filter leaves no subscription", async () => {
      useStore.setState({ filter: "zzz" });
      mocked.subscriptionsView.mockResolvedValue(subscriptionsView({ groups: [], ended: [] }));

      renderWithQuery(<SubscriptionsPage />);

      expect(await screen.findByText("No subscription matches “zzz”.")).toBeTruthy();
    });
  });

  describe("rows keep their places while the page is open", () => {
    const radio = () => endedRow({ id: "sub-10", name: "Retired Radio", letter: "R" });
    const pixel = () => subscriptionRow({ id: "sub-2", name: "Pixel Cloud", letter: "P", amount: "€25.00" });
    const resumedStreaming = () => subscriptionRow({ id: "sub-9", name: "Old Streaming", letter: "O" });

    const renderPage = (ui: ReactElement) => {
      const client = createQueryClient();
      const { unmount } = render(<QueryClientProvider client={client}>{ui}</QueryClientProvider>);
      return { client, unmount };
    };
    const refresh = (client: QueryClient) =>
      act(async () => {
        await client.invalidateQueries();
        await new Promise((resolve) => setTimeout(resolve, 0));
      });
    const endedRegion = () => within(screen.getByRole("region", { name: "Ended" }));
    const endedNames = () => endedRegion().getAllByRole("button", { name: /Old Streaming|Retired Radio/ }).map((b) => b.getAttribute("aria-label"));
    const rowOf = (name: string) => screen.getByRole("button", { name }).closest(".sub-row");
    /** Found through its row: a hidden button has no accessible name to query by. */
    const resumeButtonOf = (name: string) => rowOf(name)!.querySelector<HTMLButtonElement>(".sub-row__resume")!;

    describe("resuming in Ended", () => {
      beforeEach(() => {
        mocked.subscriptionsView.mockResolvedValue(subscriptionsView({ ended: [endedRow(), radio()] }));
      });

      const resumeFirst = async () => {
        const { client, unmount } = renderPage(<Routed />);
        await userEvent.click(await screen.findByRole("button", { name: "Ended · 2" }));
        await userEvent.click(screen.getAllByRole("button", { name: "Resume" })[0]);
        await waitFor(() => expect(mocked.subscriptionSetEnded).toHaveBeenCalledWith("sub-9", false));
        mocked.subscriptionsView.mockResolvedValue(
          subscriptionsView({ groups: [subscriptionGroup({ rows: [subscriptionRow(), resumedStreaming()] })], ended: [radio()] }),
        );
        await refresh(client);
        return { unmount };
      };

      it("keeps the resumed row where it was, grayed", async () => {
        await resumeFirst();

        expect(endedNames()).toEqual(["Old Streaming", "Retired Radio"]);
        expect(rowOf("Old Streaming")?.classList.contains("sub-row--changed")).toBe(true);
        expect(rowOf("Retired Radio")?.classList.contains("sub-row--changed")).toBe(false);
      });

      it("turns its Resume button off and shows Resumed in its slot", async () => {
        await resumeFirst();

        const resumed = resumeButtonOf("Old Streaming");
        const other = resumeButtonOf("Retired Radio");
        expect(resumed.disabled).toBe(true);
        expect(resumed.getAttribute("aria-hidden")).toBe("true");
        expect(other.disabled).toBe(false);
        expect(endedRegion().getAllByRole("button", { name: "Resume" })).toEqual([other]);
        expect(endedRegion().getAllByText("Resumed").map((mark) => mark.getAttribute("aria-hidden"))).toEqual(["false", "true"]);
      });

      it("does not move the next ended row under the cursor, so the same spot resumes nothing more", async () => {
        await resumeFirst();
        const resumed = resumeButtonOf("Old Streaming");

        await userEvent.click(resumed);

        expect(mocked.subscriptionSetEnded.mock.calls.map(([id]) => id)).toEqual(["sub-9"]);
        expect(endedNames()).toEqual(["Old Streaming", "Retired Radio"]);
        expect(rowOf("Retired Radio")?.classList.contains("sub-row--changed")).toBe(false);
      });

      it("keeps the Ended section when the last ended row is resumed", async () => {
        mocked.subscriptionsView.mockResolvedValue(subscriptionsView({ ended: [endedRow()] }));
        const { client } = renderPage(<Routed />);
        await userEvent.click(await screen.findByRole("button", { name: "Ended · 1" }));
        await userEvent.click(screen.getByRole("button", { name: "Resume" }));
        await waitFor(() => expect(mocked.subscriptionSetEnded).toHaveBeenCalledWith("sub-9", false));
        mocked.subscriptionsView.mockResolvedValue(subscriptionsView({ groups: [subscriptionGroup({ rows: [subscriptionRow(), resumedStreaming()] })], ended: [] }));

        await refresh(client);

        expect(endedNames()).toEqual(["Old Streaming"]);
        expect(endedRegion().getByText("Resumed").getAttribute("aria-hidden")).toBe("false");
      });

      it("shows the server's order again, without marks, after the search changes", async () => {
        await resumeFirst();

        mocked.subscriptionsView.mockResolvedValue(
          subscriptionsView({ groups: [subscriptionGroup({ rows: [resumedStreaming()] })], ended: [radio()] }),
        );
        act(() => useStore.setState({ filter: "o" }));

        await waitFor(() => expect(endedNames()).toEqual(["Retired Radio"]));
        expect(screen.getAllByText("Resumed").every((mark) => mark.getAttribute("aria-hidden") === "true")).toBe(true);
        expect(screen.queryByRole("button", { name: "Old Streaming" })).toBeNull();
      });

      it("shows the server's order again, without marks, when the page is opened again", async () => {
        const { unmount } = await resumeFirst();
        unmount();

        renderPage(<Routed />);

        expect(await screen.findByRole("button", { name: "Ended · 1" })).toBeTruthy();
        expect(endedNames()).toEqual(["Retired Radio"]);
        expect(screen.getAllByText("Resumed").every((mark) => mark.getAttribute("aria-hidden") === "true")).toBe(true);
      });
    });

    describe("ending from the panel", () => {
      const endLumen = async () => {
        const { client } = renderPage(<Routed />);
        mountConfirmHost();
        await userEvent.click(await rowButton(/Lumen AI/));
        await userEvent.click(await screen.findByRole("button", { name: "End Subscription…" }));
        await waitFor(() => expect(openQuestion()).not.toBeNull());
        answerQuestion(true);
        await waitFor(() => expect(mocked.subscriptionSetEnded).toHaveBeenCalledWith("sub-1", true));
        mocked.subscriptionsView.mockResolvedValue(subscriptionsView({ groups: [], ended: [endedRow({ id: "sub-1", name: "Lumen AI", letter: "L" })] }));
        mocked.subscriptionDetail.mockResolvedValue(subscriptionDetail({ next: null, ended: "Ended 31 Mar" }));
        await refresh(client);
      };
      const activeGroup = () => within(screen.getByRole("region", { name: "Next 30 days" }));

      it("keeps the row in its active group, grayed, with Ended as its next charge", async () => {
        await endLumen();

        const row = activeGroup().getByRole("button", { name: /Lumen AI/ });
        expect(row.classList.contains("sub-row--changed")).toBe(true);
        expect(within(row).getByText("Ended")).toBeTruthy();
        expect(within(row).queryByText("15 Dec")).toBeNull();
      });

      it("still opens its panel", async () => {
        await endLumen();

        const row = activeGroup().getByRole("button", { name: /Lumen AI/ });
        expect(row.getAttribute("aria-pressed")).toBe("true");
        expect((row as HTMLButtonElement).disabled).toBe(false);
        expect(screen.getByRole("complementary", { name: "Subscription" })).toBeTruthy();
      });
    });

    describe("a subscription deleted meanwhile", () => {
      it("stays in its place, grayed, marked Deleted and not openable", async () => {
        mocked.subscriptionsView.mockResolvedValue(subscriptionsView({ groups: [subscriptionGroup({ rows: [subscriptionRow(), pixel()] })] }));
        const { client } = renderPage(<Routed />);
        await rowButton(/Lumen AI/);
        mocked.subscriptionsView.mockResolvedValue(subscriptionsView({ groups: [subscriptionGroup({ rows: [pixel()] })] }));

        await refresh(client);

        const row = screen.getByRole<HTMLButtonElement>("button", { name: /Lumen AI/ });
        expect(row.classList.contains("sub-row--changed")).toBe(true);
        expect(within(row).getByText("Deleted")).toBeTruthy();
        expect(row.disabled).toBe(true);
        expect(screen.getAllByRole("button", { name: /Lumen AI|Pixel Cloud/ }).map((b) => b.getAttribute("data-row"))).toEqual(["sub-1", "sub-2"]);
      });
    });

    describe("a subscription that appears meanwhile", () => {
      it("joins the end of its group, and the end of Ended", async () => {
        mocked.subscriptionsView.mockResolvedValue(subscriptionsView({ groups: [subscriptionGroup({ rows: [subscriptionRow(), pixel()] })], ended: [endedRow()] }));
        const { client } = renderPage(<Routed />);
        await userEvent.click(await screen.findByRole("button", { name: "Ended · 1" }));
        const daily = subscriptionRow({ id: "sub-3", name: "Daily Reader", letter: "D" });
        mocked.subscriptionsView.mockResolvedValue(
          subscriptionsView({ groups: [subscriptionGroup({ rows: [daily, subscriptionRow(), pixel()] })], ended: [radio(), endedRow()] }),
        );

        await refresh(client);

        const group = within(screen.getByRole("region", { name: "Next 30 days" }));
        expect(group.getAllByRole("button").map((b) => b.getAttribute("data-row"))).toEqual(["sub-1", "sub-2", "sub-3"]);
        expect(endedNames()).toEqual(["Old Streaming", "Retired Radio"]);
      });
    });
  });
});
