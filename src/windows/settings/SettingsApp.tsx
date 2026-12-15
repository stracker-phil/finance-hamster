import { MenuHost } from "../../components/MenuHost";
import { useCallback, useEffect, useState } from "react";
import { QueryClientProvider, type QueryClient } from "@tanstack/react-query";
import { UserRound } from "lucide-react";
import { api } from "../../api";
import { ConfirmHost } from "../../components/ConfirmSheet";
import { Toasts } from "../../components/Toasts";
import { resolveSettingsTarget, SettingsWindow, TooltipHost, useRecordedOverlays, type SettingsReveal } from "@burrow/ui";
import { useT } from "../../i18n";
import { useProfiles } from "../../queries/profiles";
import { queryClient as defaultClient } from "../../queries/queryClient";
import { useEvents } from "../../queries/useEvents";
import { useLook } from "../../queries/useLook";
import { SETTINGS_PAGES } from "../../settings/pages";

interface Shown {
  page: string;
  reveal?: SettingsReveal;
}

/** The page a page, detail or row id opens, and the row to reveal there; a new object per ask, so asking for
 *  the same row again washes it again. */
function shownAt(id: string | undefined): Shown {
  const target = resolveSettingsTarget(SETTINGS_PAGES, id);
  return { page: target?.page ?? SETTINGS_PAGES[0].id, reveal: target?.row ? { row: target.row } : undefined };
}

/** The page or row Rust opened the window at (`?page=`); later ones arrive as `open_settings`. */
const initialShown = () => shownAt(new URLSearchParams(window.location.search).get("page") ?? undefined);

/** The profile whose settings these are, in the foot of the page list as in the main window's sidebar (ADR 0061). */
function ProfileRow({ name }: { name: string }) {
  const label = useT().settings.window.profile(name);
  return (
    <span className="settings-profile" role="status" aria-label={label} title={label}>
      <UserRound size={14} />
      <span className="profile-btn__name">{name}</span>
    </span>
  );
}

function SettingsRoot() {
  useRecordedOverlays();
  const [shown, setShown] = useState(initialShown);
  const open = useCallback((id: string) => setShown(shownAt(id)), []);
  const { data: profiles } = useProfiles();
  const profile = profiles?.profiles.find((p) => p.id === profiles.active);
  useEffect(() => {
    const unlisten = api.listen("open_settings", open);
    return () => void unlisten.then((stop) => stop()).catch(() => {});
  }, [open]);
  useEvents();
  useLook();
  return (
    <>
      <SettingsWindow
        pages={SETTINGS_PAGES}
        page={shown.page}
        reveal={shown.reveal}
        onPageChange={(page) => setShown({ page })}
        navFooter={profile && <ProfileRow name={profile.name} />}
        texts={useT().settings.window}
      />
      <Toasts />
      <ConfirmHost />
      <MenuHost />
      <TooltipHost />
    </>
  );
}

/** The Settings window's page; tests pass a fresh query client. */
export function SettingsApp({ client = defaultClient }: { client?: QueryClient }) {
  return (
    <QueryClientProvider client={client}>
      <SettingsRoot />
    </QueryClientProvider>
  );
}
