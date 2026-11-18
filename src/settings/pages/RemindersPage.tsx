import type { Reminder } from "../../api";
import { SavedInput } from "../../components/SavedInput";
import { useT } from "../../i18n";
import { useSettings, useUpdateSettings } from "../../queries/settings";
import { useSubscriptions } from "../../queries/subscriptions";
import { Group, Row, Segmented, Switch } from "../controls";

export function RemindersPage() {
  const { data: settings } = useSettings();
  const { mutate } = useUpdateSettings();
  const text = useT().settings.reminders;
  // The same choices and words as the subscription sheet, from Rust.
  const reminders = useSubscriptions("").data?.reminders ?? [];
  return (
    <>
      <Group title={text.subscriptions} anchor="reminders-subscriptions">
        <Row label={text.defaultReminder} description={text.defaultReminderDescription} anchor="default-reminder">
          <Segmented<Reminder> label={text.defaultReminderLabel} options={reminders} value={settings?.defaultReminder} onChange={(defaultReminder) => mutate({ defaultReminder })} />
        </Row>
        <Switch
          label={text.priceChanges}
          description={text.priceChangesDescription}
          anchor="price-changes"
          checked={settings?.remindPriceChanges ?? true}
          onChange={(remindPriceChanges) => mutate({ remindPriceChanges })}
        />
      </Group>
      <Group title={text.statements} anchor="reminders-statements">
        <Row label={text.importAfter} description={text.importAfterDescription} htmlFor="import-after" anchor="import-after">
          <SavedInput
            id="import-after"
            className="settings-number"
            inputMode="numeric"
            value={String(settings?.importAfterDays ?? 30)}
            onSave={(text) => {
              const days = Number(text.trim());
              if (Number.isInteger(days) && days >= 1) mutate({ importAfterDays: days });
            }}
          />
          <span className="settings-value">{text.days}</span>
        </Row>
        <Switch
          label={text.gaps}
          description={text.gapsDescription}
          anchor="gaps"
          checked={settings?.remindGaps ?? true}
          onChange={(remindGaps) => mutate({ remindGaps })}
        />
      </Group>
      <Group title={text.taxYear} anchor="reminders-tax-year">
        <Switch
          label={text.filing}
          description={text.filingDescription}
          anchor="filing"
          checked={settings?.remindFiling ?? true}
          onChange={(remindFiling) => mutate({ remindFiling })}
        />
        <Switch
          label={text.yearEnd}
          description={text.yearEndDescription}
          anchor="year-end"
          checked={settings?.remindQuestions ?? true}
          onChange={(remindQuestions) => mutate({ remindQuestions })}
        />
      </Group>
    </>
  );
}
