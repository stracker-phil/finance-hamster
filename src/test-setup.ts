import "@testing-library/jest-dom/vitest";
import { afterEach } from "vitest";
import { cleanup, configure } from "@testing-library/react";
import { installDomStubs, resetWindowState } from "@burrow/ui/testing";
import { setLanguage } from "./i18n";

configure({ asyncUtilTimeout: 3000 });

installDomStubs();

afterEach(() => {
  cleanup();
  setLanguage("en");
  resetWindowState();
  localStorage.clear();
});
