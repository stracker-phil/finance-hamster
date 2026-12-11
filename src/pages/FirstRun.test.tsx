import { screen, waitFor } from "@testing-library/react";
import { shownToasts } from "@burrow/ui";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { MenuHost } from "../components/menu";
import { useStore } from "../state/store";
import { account } from "../test/accounts";
import { settings } from "../test/settings";
import { importPreview } from "../test/statements";
import { renderWithQuery } from "../test/renderWithQuery";
import { FirstRun } from "./FirstRun";

const mocked = vi.mocked(api, true);

function renderFirstRun() {
  const onAccountAdded = vi.fn();
  const onDone = vi.fn();
  renderWithQuery(<FirstRun onAccountAdded={onAccountAdded} onDone={onDone} />);
  return { onAccountAdded, onDone };
}

async function addAccount() {
  await userEvent.type(screen.getByLabelText("Name"), "Private");
  await userEvent.type(screen.getByLabelText("IBAN"), "AT00 0000 0000 0000 0001");
  await userEvent.click(screen.getByRole("button", { name: "Continue" }));
}

beforeEach(() => {
  vi.clearAllMocks();
  useStore.setState({ importPreview: null, menu: null });
  mocked.addAccount.mockResolvedValue(account());
  mocked.updateSettings.mockResolvedValue(settings());
});

describe("FirstRun account step", () => {
  it("starts with step 1 of 2 asking for the first account", () => {
    renderFirstRun();

    expect(screen.getByText("Step 1 of 2")).toBeTruthy();
    expect(screen.getByRole("heading", { name: "Add your first account" })).toBeTruthy();
  });

  it("keeps Continue disabled until the account has a name and an IBAN", async () => {
    renderFirstRun();
    const next = screen.getByRole("button", { name: "Continue" });
    expect(next.hasAttribute("disabled")).toBe(true);

    await userEvent.type(screen.getByLabelText("Name"), "Private");
    expect(next.hasAttribute("disabled")).toBe(true);

    await userEvent.type(screen.getByLabelText("IBAN"), "AT00 0000 0000 0000 0001");
    expect(next.hasAttribute("disabled")).toBe(false);
  });

  it("saves the account, tells the app and moves on to the statement step", async () => {
    const { onAccountAdded } = renderFirstRun();

    await addAccount();

    expect(await screen.findByRole("heading", { name: "Import your first statement" })).toBeTruthy();
    expect(mocked.addAccount).toHaveBeenCalledWith(expect.objectContaining({ name: "Private", iban: "AT00 0000 0000 0000 0001", own: true }));
    expect(onAccountAdded).toHaveBeenCalled();
    expect(screen.getByText("Step 2 of 2")).toBeTruthy();
  });

  it("stays on the account step and shows the problem when the account is rejected", async () => {
    mocked.addAccount.mockRejectedValue({ kind: "invalid_input", message: "Invalid input", code: null, field: { path: "account.iban", message: "This IBAN is not valid" } });
    const { onAccountAdded } = renderFirstRun();

    await addAccount();

    expect((await screen.findByRole("alert")).textContent).toBe("This IBAN is not valid");
    expect(onAccountAdded).not.toHaveBeenCalled();
    expect(screen.getByText("Step 1 of 2")).toBeTruthy();
  });
});

describe("FirstRun without transactions", () => {
  it("offers to set up for documents and tax years only", () => {
    renderFirstRun();

    expect(screen.getByText(/^Only documents and tax years, /)).toBeTruthy();
    expect(screen.getByRole("button", { name: "Set Up Without Transactions" })).toBeTruthy();
  });

  it("saves the profile as without transactions when chosen, without adding an account", async () => {
    mocked.updateSettings.mockResolvedValue(settings({ transactions: false }));
    renderFirstRun();

    await userEvent.click(screen.getByRole("button", { name: "Set Up Without Transactions" }));

    expect(mocked.updateSettings).toHaveBeenCalledWith({ transactions: false });
    expect(mocked.addAccount).not.toHaveBeenCalled();
  });

  it("shows the problem when the setting cannot be saved", async () => {
    mocked.updateSettings.mockRejectedValue({ kind: "io", message: "Disk full", code: null });
    renderFirstRun();

    await userEvent.click(screen.getByRole("button", { name: "Set Up Without Transactions" }));

    await waitFor(() => expect(shownToasts().map((t) => t.message)).toContain("Disk full"));
  });

  it("offers no alternative on the statement step", async () => {
    renderFirstRun();
    await addAccount();

    await screen.findByRole("heading", { name: "Import your first statement" });
    expect(screen.queryByRole("button", { name: "Set Up Without Transactions" })).toBeNull();
  });
});

describe("FirstRun profile switcher", () => {
  it("shows the active profile in the titlebar", async () => {
    renderFirstRun();

    expect((await screen.findByRole("button", { name: "Profile: Demo" })).textContent).toBe("Demo");
  });

  it("switches to another profile chosen from its menu", async () => {
    mocked.profilesList.mockResolvedValue({ active: "p1", profiles: [{ id: "p1", name: "Demo" }, { id: "p2", name: "Alex" }] });
    renderWithQuery(
      <>
        <FirstRun onAccountAdded={vi.fn()} onDone={vi.fn()} />
        <MenuHost />
      </>,
    );

    await userEvent.click(await screen.findByRole("button", { name: "Profile: Demo" }));
    await userEvent.click(screen.getByRole("menuitemradio", { name: "Alex" }));

    expect(mocked.profileSwitch).toHaveBeenCalledWith("p2");
  });
});

describe("FirstRun statement step", () => {
  it("names the open tax year and says its rules are built in", async () => {
    mocked.listTaxYears.mockResolvedValue([
      { year: 2025, state: "closed", ruleset: "2025 v2" },
      { year: 2026, state: "open", ruleset: "2026 v1" },
    ]);
    renderFirstRun();

    await addAccount();

    expect(await screen.findByText("Tax year 2026 is ready, with its tax rules built in.")).toBeTruthy();
  });

  it("names the newest of several open tax years", async () => {
    mocked.listTaxYears.mockResolvedValue([
      { year: 2027, state: "open", ruleset: "2027 v1" },
      { year: 2026, state: "open", ruleset: "2026 v1" },
    ]);
    renderFirstRun();

    await addAccount();

    expect(await screen.findByText("Tax year 2027 is ready, with its tax rules built in.")).toBeTruthy();
  });

  it("mentions no tax year when none is open", async () => {
    mocked.listTaxYears.mockResolvedValue([{ year: 2025, state: "closed", ruleset: "2025 v2" }]);
    renderFirstRun();

    await addAccount();

    await screen.findByRole("heading", { name: "Import your first statement" });
    await waitFor(() => expect(mocked.listTaxYears).toHaveBeenCalled());
    expect(screen.queryByText(/is ready, with its tax rules built in/)).toBeNull();
  });

  it("finishes on Skip for Now without importing", async () => {
    const { onDone } = renderFirstRun();
    await addAccount();

    await userEvent.click(await screen.findByRole("button", { name: "Skip for Now" }));

    expect(onDone).toHaveBeenCalled();
    expect(mocked.statementImportChoose).not.toHaveBeenCalled();
  });

  it("asks for a statement PDF on Import Statement and opens the Import sheet with what was read", async () => {
    const preview = importPreview();
    mocked.statementImportChoose.mockResolvedValue(preview);
    renderFirstRun();
    await addAccount();

    await userEvent.click(await screen.findByRole("button", { name: "Import Statement…" }));

    await waitFor(() => expect(useStore.getState().importPreview).toEqual(preview));
  });
});
