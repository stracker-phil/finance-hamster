import { screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { renderWithQuery } from "../test/renderWithQuery";
import { DetailLayout } from "./DetailLayout";

const mocked = vi.mocked(api, true);

beforeEach(() => {
  vi.clearAllMocks();
});

describe("DetailLayout", () => {
  it("shows the PDF preview of its source next to the sidebar named by its label", async () => {
    renderWithQuery(
      <DetailLayout source={{ kind: "statement", id: "st-1" }} label="Statement" fileTitle="Statements/demo.pdf">
        <p>Facts</p>
      </DetailLayout>,
    );

    expect(within(screen.getByRole("complementary", { name: "Statement" })).getByText("Facts")).toBeTruthy();
    expect(screen.getByTitle("Statements/demo.pdf")).toBeTruthy();
    await waitFor(() => expect(mocked.pdfViewShow).toHaveBeenCalledWith({ kind: "statement", id: "st-1" }, expect.anything()));
  });

  it("puts the banners in the sidebar before its children", () => {
    renderWithQuery(
      <DetailLayout source={{ kind: "document", id: "doc-1" }} label="Document" banners={<p role="status">Locked</p>}>
        <p>Form</p>
      </DetailLayout>,
    );

    const side = screen.getByRole("complementary", { name: "Document" });
    const banner = within(side).getByRole("status");
    expect((banner.compareDocumentPosition(within(side).getByText("Form")) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0).toBe(true);
  });

  it("shows no banner outside the sidebar, so the PDF's frame stays put", () => {
    renderWithQuery(
      <DetailLayout source={{ kind: "document", id: "doc-1" }} label="Document" banners={<p role="status">Locked</p>}>
        <p>Form</p>
      </DetailLayout>,
    );

    const side = screen.getByRole("complementary", { name: "Document" });
    expect(screen.getAllByRole("status")).toEqual(within(side).getAllByRole("status"));
  });

  it("shows the empty note instead of a preview when there is no source", () => {
    renderWithQuery(
      <DetailLayout source={null} label="Other" empty={<p>No PDF yet</p>}>
        <p>Details</p>
      </DetailLayout>,
    );

    expect(screen.getByText("No PDF yet")).toBeTruthy();
    expect(mocked.pdfViewShow).not.toHaveBeenCalled();
  });
});
