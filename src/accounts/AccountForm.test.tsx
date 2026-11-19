import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { account } from "../test/accounts";
import { AccountForm } from "./AccountForm";

const mocked = vi.mocked(api, true);

const STATEMENT_NAME = "Name on other statements";

beforeEach(() => {
  vi.clearAllMocks();
  mocked.addAccount.mockResolvedValue(account());
  mocked.editAccount.mockResolvedValue(undefined);
});

describe("AccountForm span", () => {
  const OPENED = "Opened on";
  const CLOSED = "Closed on";

  it("shows empty Opened on and Closed on fields for a new account", () => {
    render(<AccountForm submitLabel="Add Account" onSaved={() => {}} />);

    expect(screen.getByLabelText<HTMLInputElement>(OPENED).value).toBe("");
    expect(screen.getByLabelText<HTMLInputElement>(CLOSED).value).toBe("");
  });

  it("prefills both dates from the account being edited", () => {
    render(<AccountForm account={account({ openedOn: "2024-03-01", closedOn: "2026-06-30" })} submitLabel="Save" onSaved={() => {}} />);

    expect(screen.getByLabelText<HTMLInputElement>(OPENED).value).toBe("2024-03-01");
    expect(screen.getByLabelText<HTMLInputElement>(CLOSED).value).toBe("2026-06-30");
  });

  it("sends the typed dates when adding", async () => {
    render(<AccountForm submitLabel="Add Account" onSaved={() => {}} />);
    await userEvent.type(screen.getByLabelText("Name"), "Private");
    await userEvent.type(screen.getByLabelText("IBAN"), "AT61 1904 3002 3457 3201");
    await userEvent.type(screen.getByLabelText(OPENED), "2024-03-01");
    await userEvent.type(screen.getByLabelText(CLOSED), "2026-06-30");

    await userEvent.click(screen.getByRole("button", { name: "Add Account" }));

    await waitFor(() => expect(mocked.addAccount).toHaveBeenCalledWith(expect.objectContaining({ openedOn: "2024-03-01", closedOn: "2026-06-30" })));
  });

  it("sends the account's dates unchanged when editing", async () => {
    render(<AccountForm account={account({ id: "acc-7", openedOn: "2024-03-01", closedOn: "2026-06-30" })} submitLabel="Save" onSaved={() => {}} />);

    await userEvent.click(screen.getByRole("button", { name: "Save" }));

    await waitFor(() => expect(mocked.editAccount).toHaveBeenCalledWith("acc-7", expect.objectContaining({ openedOn: "2024-03-01", closedOn: "2026-06-30" })));
  });

  it("sends null for a date that was cleared", async () => {
    render(<AccountForm account={account({ id: "acc-7", openedOn: "2024-03-01", closedOn: "2026-06-30" })} submitLabel="Save" onSaved={() => {}} />);
    await userEvent.clear(screen.getByLabelText(CLOSED));

    await userEvent.click(screen.getByRole("button", { name: "Save" }));

    await waitFor(() => expect(mocked.editAccount).toHaveBeenCalledWith("acc-7", expect.objectContaining({ openedOn: "2024-03-01", closedOn: null })));
  });

  it.each([
    ["account.openedOn", OPENED],
    ["account.closedOn", CLOSED],
  ])("shows the error Rust reports for %s under its field", async (path, label) => {
    mocked.editAccount.mockRejectedValue({ kind: "invalid_input", message: `${path}: Not a valid date`, code: null, field: { path, message: "Not a valid date" } });
    render(<AccountForm account={account()} submitLabel="Save" onSaved={() => {}} />);

    await userEvent.click(screen.getByRole("button", { name: "Save" }));

    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toBe("Not a valid date");
    const field = screen.getByLabelText(label);
    expect(field.getAttribute("aria-invalid")).toBe("true");
    expect(field.getAttribute("aria-describedby")).toBe(alert.id);
  });
});

describe("AccountForm statement name", () => {
  it("shows the account's statement name when editing", () => {
    render(<AccountForm account={account({ statementName: "Haushaltskonto" })} submitLabel="Save" onSaved={() => {}} />);

    expect(screen.getByLabelText<HTMLInputElement>(STATEMENT_NAME).value).toBe("Haushaltskonto");
  });

  it("starts empty for an account without one", () => {
    render(<AccountForm account={account({ statementName: null })} submitLabel="Save" onSaved={() => {}} />);

    expect(screen.getByLabelText<HTMLInputElement>(STATEMENT_NAME).value).toBe("");
  });

  it("suggests an English example name in English", () => {
    render(<AccountForm submitLabel="Add Account" onSaved={() => {}} />);

    expect(screen.getByLabelText<HTMLInputElement>(STATEMENT_NAME).placeholder).toBe("Household account");
  });

  it("explains the field with a hint", () => {
    render(<AccountForm submitLabel="Add Account" onSaved={() => {}} />);

    expect(screen.getByText(/How your other accounts' statements name this one/)).toBeTruthy();
  });

  it("disables the field while One of my accounts is off and keeps it in place", async () => {
    render(<AccountForm submitLabel="Add Account" onSaved={() => {}} />);
    const field = screen.getByLabelText(STATEMENT_NAME);
    expect(field).toBeEnabled();

    await userEvent.click(screen.getByRole("switch", { name: /One of my accounts/ }));

    expect(screen.getByLabelText(STATEMENT_NAME)).toBe(field);
    expect(field).toBeDisabled();
  });

  describe("when adding", () => {
    const fillRequired = async () => {
      await userEvent.type(screen.getByLabelText("Name"), "Private");
      await userEvent.type(screen.getByLabelText("IBAN"), "AT61 1904 3002 3457 3201");
    };

    it("sends the trimmed name", async () => {
      render(<AccountForm submitLabel="Add Account" onSaved={() => {}} />);
      await fillRequired();
      await userEvent.type(screen.getByLabelText(STATEMENT_NAME), "  Haushaltskonto ");

      await userEvent.click(screen.getByRole("button", { name: "Add Account" }));

      await waitFor(() =>
        expect(mocked.addAccount).toHaveBeenCalledWith({
          name: "Private",
          bank: "",
          iban: "AT61 1904 3002 3457 3201",
          own: true,
          statementName: "Haushaltskonto",
          openedOn: null,
          closedOn: null,
        }),
      );
    });

    it.each(["", "   "])("sends null when the field holds %j", async (typed) => {
      render(<AccountForm submitLabel="Add Account" onSaved={() => {}} />);
      await fillRequired();
      if (typed) await userEvent.type(screen.getByLabelText(STATEMENT_NAME), typed);

      await userEvent.click(screen.getByRole("button", { name: "Add Account" }));

      await waitFor(() => expect(mocked.addAccount).toHaveBeenCalledWith(expect.objectContaining({ statementName: null })));
    });
  });

  describe("when editing", () => {
    it("sends the trimmed name", async () => {
      render(<AccountForm account={account({ id: "acc-7" })} submitLabel="Save" onSaved={() => {}} />);
      await userEvent.type(screen.getByLabelText(STATEMENT_NAME), " Sparbuch ");

      await userEvent.click(screen.getByRole("button", { name: "Save" }));

      await waitFor(() =>
        expect(mocked.editAccount).toHaveBeenCalledWith("acc-7", {
          name: "Private",
          bank: "Example Bank",
          own: true,
          statementName: "Sparbuch",
          openedOn: null,
          closedOn: null,
        }),
      );
    });

    it("sends null after the name is cleared", async () => {
      render(<AccountForm account={account({ id: "acc-7", statementName: "Haushaltskonto" })} submitLabel="Save" onSaved={() => {}} />);
      await userEvent.clear(screen.getByLabelText(STATEMENT_NAME));

      await userEvent.click(screen.getByRole("button", { name: "Save" }));

      await waitFor(() => expect(mocked.editAccount).toHaveBeenCalledWith("acc-7", expect.objectContaining({ statementName: null })));
    });
  });

  it("shows a field error under the field and hides the hint", async () => {
    mocked.editAccount.mockRejectedValue({
      kind: "invalid_input",
      message: "account.statementName: Already used by another account",
      code: null,
      field: { path: "account.statementName", message: "Already used by another account" },
    });
    render(<AccountForm account={account()} submitLabel="Save" onSaved={() => {}} />);
    await userEvent.type(screen.getByLabelText(STATEMENT_NAME), "Haushaltskonto");

    await userEvent.click(screen.getByRole("button", { name: "Save" }));

    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toBe("Already used by another account");
    const field = screen.getByLabelText(STATEMENT_NAME);
    expect(field.getAttribute("aria-invalid")).toBe("true");
    expect(field.getAttribute("aria-describedby")).toBe(alert.id);
    expect(screen.queryByText(/How your other accounts' statements name this one/)).toBeNull();
  });
});
