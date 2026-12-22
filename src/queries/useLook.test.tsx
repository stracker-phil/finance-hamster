import { act, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { useT } from "../i18n";
import { renderWithQuery } from "../test/renderWithQuery";
import { settings } from "../test/settings";
import { useLook } from "./useLook";

const mocked = vi.mocked(api, true);

function Probe() {
  useLook();
  return <p>{useT().settings.appearance.languageGroup}</p>;
}

const root = document.documentElement;
const originalMatchMedia = window.matchMedia;
let systemDark = false;
let listeners = new Set<() => void>();

function setSystemDark(value: boolean) {
  systemDark = value;
  act(() => {
    for (const listener of [...listeners]) listener();
  });
}

describe("useLook", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    localStorage.clear();
    delete root.dataset.scheme;
    delete root.dataset.accent;
    systemDark = false;
    listeners = new Set();
    window.matchMedia = (() => ({
      get matches() {
        return systemDark;
      },
      addEventListener: (_type: string, listener: () => void) => listeners.add(listener),
      removeEventListener: (_type: string, listener: () => void) => listeners.delete(listener),
    })) as unknown as typeof window.matchMedia;
  });

  afterEach(() => {
    window.matchMedia = originalMatchMedia;
    localStorage.clear();
    delete root.dataset.scheme;
    delete root.dataset.accent;
  });

  describe("appearance", () => {
    it.each(["light", "dark"] as const)("sets the saved %s scheme and accent on the window", async (appearance) => {
      mocked.getSettings.mockResolvedValue(settings({ appearance, accent: "blue" }));

      renderWithQuery(<Probe />);

      await waitFor(() => expect(root.dataset.accent).toBe("blue"));
      expect(root.dataset.scheme).toBe(appearance);
    });

    it("shows the remembered look while the settings are still loading", async () => {
      localStorage.setItem("burrow.appearance", JSON.stringify({ scheme: { light: "dark", dark: "dark" }, accent: "blue" }));
      mocked.getSettings.mockReturnValue(new Promise(() => {}));

      renderWithQuery(<Probe />);

      await waitFor(() => expect(root.dataset.scheme).toBe("dark"));
      expect(root.dataset.accent).toBe("blue");
    });

    it("follows macOS dark mode while the appearance is Automatic", async () => {
      mocked.getSettings.mockResolvedValue(settings({ appearance: "system", accent: "blue" }));
      renderWithQuery(<Probe />);
      await waitFor(() => expect(root.dataset.accent).toBe("blue"));
      expect(root.dataset.scheme).toBe("light");

      setSystemDark(true);
      expect(root.dataset.scheme).toBe("dark");

      setSystemDark(false);
      expect(root.dataset.scheme).toBe("light");
    });

    it("keeps a saved scheme when macOS switches mode", async () => {
      mocked.getSettings.mockResolvedValue(settings({ appearance: "light", accent: "blue" }));
      renderWithQuery(<Probe />);
      await waitFor(() => expect(root.dataset.accent).toBe("blue"));

      setSystemDark(true);

      expect(root.dataset.scheme).toBe("light");
    });
  });

  it("shows German once the saved language is German", async () => {
    mocked.getSettings.mockResolvedValue(settings({ language: "de" }));

    renderWithQuery(<Probe />);

    expect(await screen.findByText("Sprache")).toBeTruthy();
    expect(document.documentElement.lang).toBe("de");
  });

  it("stays English while the settings load", () => {
    mocked.getSettings.mockReturnValue(new Promise(() => {}));

    renderWithQuery(<Probe />);

    expect(screen.getByText("Language")).toBeTruthy();
  });

  it("stays English when the saved language is English", async () => {
    mocked.getSettings.mockResolvedValue(settings({ language: "en" }));

    renderWithQuery(<Probe />);

    expect(await screen.findByText("Language")).toBeTruthy();
    expect(document.documentElement.lang).toBe("en");
  });
});
