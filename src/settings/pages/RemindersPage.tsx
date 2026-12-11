import { api, type Permission, type Reminder } from "../../api";
import { SavedInput } from "../../components/SavedInput";
import { useT } from "../../i18n";
import { showError } from "../../lib/undoToast";
import { useNotificationPermission } from "../../queries/notifications";
import { useSettings, useUpdateSettings } from "../../queries/settings";
import { useSubscriptions } from "../../queries/subscriptions";
import { SegmentedControl } from "@burrow/ui";
import { segmentsOf } from "../../lib/segments";
import { Group, Row, Switch } from "../controls";

/** A button only while a reminder could pass unseen (ADR 0093). */
function NotificationsGroup() {
  const text = useT().settings.reminders;
  const permission: Permission = useNotificationPermission().data ?? "unknown";
  const fixable = permission === "temporary" || permission === "off" || permission === "notAsked";
  return (
    <Group title={text.notifications} anchor="reminders-notifications">
      <Row label={text.notificationsState[permission]} description={text.notificationsDescription[permission]} anchor="notifications">
        {fixable && (
          <button className="btn btn--small" onClick={() => void api.fixNotifications().catch(showError)}>
            {permission === "notAsked" ? text.allow : text.openSystemSettings}
          </button>
        )}
      </Row>
    </Group>
  );
}

export function RemindersPage() {
  const { data: settings } = useSettings();
  const { mutate } = useUpdateSettings();
  const text = useT().settings.reminders;
  // The same choices and words as the subscription sheet, from Rust.
  const reminders = useSubscriptions("").data?.reminders ?? [];
  return (
    <>
      <NotificationsGroup />
      <Group title={text.subscriptions} anchor="reminders-subscriptions">
        <Row label={text.defaultReminder} description={text.defaultReminderDescription} anchor="default-reminder">
          <SegmentedControl<Reminder> label={text.defaultReminderLabel} {...segmentsOf(reminders)} value={settings?.defaultReminder ?? null} onChange={(defaultReminder) => mutate({ defaultReminder })} />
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
        <Switch
          label={text.month}
          description={text.monthDescription}
          anchor="month"
          checked={settings?.remindMonth ?? true}
          onChange={(remindMonth) => mutate({ remindMonth })}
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
