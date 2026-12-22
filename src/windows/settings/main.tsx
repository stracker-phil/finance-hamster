import React from "react";
import ReactDOM from "react-dom/client";
import { ErrorBoundary } from "../../components/ErrorBoundary";
import { applyRememberedAppearance, setUsageRecorder } from "@burrow/ui";
import { useStore } from "../../state/store";
import { api } from "../../api";
import "../../styles";
import { SettingsApp } from "./SettingsApp";

if (import.meta.env.VITE_DEV_HOOKS === "1") window.hamster = useStore;

applyRememberedAppearance();
setUsageRecorder(api.usageRecord);

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <ErrorBoundary>
      <SettingsApp />
    </ErrorBoundary>
  </React.StrictMode>,
);
