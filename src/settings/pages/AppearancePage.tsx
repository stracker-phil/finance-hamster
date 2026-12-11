import { AccentRow, AppearanceRow, Group, SegmentedRow, Switch } from "@burrow/ui";
import type { Accent, Language } from "../../api";
import { useT } from "../../i18n";
import { useSettings, useUpdateSettings } from "../../queries/settings";

export function AppearancePage() {
  const { data: settings } = useSettings();
  const { mutate } = useUpdateSettings();
  const text = useT().settings.appearance;
  return (
    <>
      <Group title={text.languageGroup} anchor="language-group">
        <SegmentedRow<Language>
          label={text.language}
          description={text.languageDescription}
          anchor="language"
          options={["en", "de"]}
          labels={{ en: "English", de: "Deutsch" }}
          value={settings?.language ?? null}
          onChange={(language) => mutate({ language })}
        />
      </Group>
      <Group title={text.theme} anchor="theme">
        <AppearanceRow anchor="mode" value={settings?.appearance ?? null} onChange={(appearance) => mutate({ appearance })} texts={text} />
        <AccentRow
          anchor="accent"
          description={text.accentDescription}
          names={text.accents}
          value={settings?.accent ?? null}
          onChange={(accent) => mutate({ accent: accent as Accent })}
          texts={text}
        />
      </Group>
      <Group title={text.amounts} anchor="amounts">
        <Switch
          label={text.originalCurrency}
          description={text.originalCurrencyDescription}
          anchor="original-currency"
          checked={settings?.showOriginalCurrency ?? true}
          onChange={(showOriginalCurrency) => mutate({ showOriginalCurrency })}
        />
      </Group>
    </>
  );
}
