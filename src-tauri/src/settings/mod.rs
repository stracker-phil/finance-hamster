//! The owner's preferences in `settings.json` (ADR 0013, ADR 0026): language and look in the app folder's
//! file, the rest in the active profile's (ADR 0061).

pub mod commands;

use std::path::Path;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::error::AppResult;
use crate::subscriptions::store::Reminder;
use burrow_core::json_file::{JsonFile, Loaded};
use burrow_core::lock::MutexExt;

pub const FILE_NAME: &str = "settings.json";

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub enum Accent {
    #[default]
    System,
    Orange,
    Gold,
    Red,
    Magenta,
    Purple,
    Indigo,
    Blue,
    Teal,
    Graphite,
}

/// How amounts read: `1,234.56` or `1.234,56`; the language picks it (ADR 0102).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NumberFormat {
    #[default]
    DotDecimal,
    CommaDecimal,
}

/// The language of the window, the menu and the notifications (ADR 0050).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub enum Language {
    #[default]
    En,
    De,
}

impl Language {
    pub fn number_format(self) -> NumberFormat {
        match self {
            Language::En => NumberFormat::DotDecimal,
            Language::De => NumberFormat::CommaDecimal,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct Settings {
    pub language: Language,
    pub appearance: Appearance,
    pub accent: Accent,
    /// Shows a card payment's original amount (`USD 24.00`) beside the euro amount.
    pub show_original_currency: bool,
    /// Transfers between two of the owner's accounts show as Transfer and never count twice.
    pub hide_own_transfers: bool,
    /// The profile keeps bank statements and subscriptions; off, it holds only documents and tax years (ADR 0109).
    pub transactions: bool,
    /// The tax year asks for home office days; off for a job without home office, which then counts 0 (ADR 0112).
    pub home_office: bool,
    /// Days an excluded document stays in the Archive before it can be deleted.
    pub archive_days: u32,
    /// The reminder a new subscription starts with.
    pub default_reminder: Reminder,
    /// A notification when a charge differs from its subscription's plan.
    pub remind_price_changes: bool,
    /// Days after an account's last statement ends before the import reminder.
    pub import_after_days: u32,
    /// A notification when the statements of an account have a gap.
    pub remind_gaps: bool,
    /// From the 7th, every 48 hours until the previous month is imported and reviewed.
    pub remind_month: bool,
    /// On 1 March, once the previous tax year can be closed.
    pub remind_filing: bool,
    /// In December, a look at the open tax year before it ends (named for its first use, the year check).
    pub remind_questions: bool,
    /// The payslip panel beside the tax year page is open.
    pub payslip_panel: bool,
    /// The owner's name on the tax year report's cover; empty leaves it off.
    pub report_name: String,
    /// The Steuernummer on the tax year report's cover; empty leaves it off.
    pub tax_number: String,
    /// The SV-Nummer beside the Steuernummer; empty leaves it off.
    pub sv_number: String,
    /// The usage log records what the owner does (ADR 0123).
    pub record_usage: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: Language::default(),
            appearance: Appearance::default(),
            accent: Accent::default(),
            show_original_currency: true,
            hide_own_transfers: true,
            transactions: true,
            home_office: true,
            archive_days: 7,
            default_reminder: Reminder::ThreeDays,
            remind_price_changes: true,
            import_after_days: 30,
            remind_gaps: true,
            remind_month: true,
            remind_filing: true,
            remind_questions: true,
            payslip_panel: false,
            report_name: String::new(),
            tax_number: String::new(),
            sv_number: String::new(),
            record_usage: true,
        }
    }
}

/// The fields to change; absent ones keep their value.
#[derive(Deserialize, Clone, Debug, Default, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts", optional_fields)]
pub struct SettingsPatch {
    pub language: Option<Language>,
    pub appearance: Option<Appearance>,
    pub accent: Option<Accent>,
    pub show_original_currency: Option<bool>,
    pub hide_own_transfers: Option<bool>,
    pub transactions: Option<bool>,
    pub home_office: Option<bool>,
    pub archive_days: Option<u32>,
    pub default_reminder: Option<Reminder>,
    pub remind_price_changes: Option<bool>,
    pub import_after_days: Option<u32>,
    pub remind_gaps: Option<bool>,
    pub remind_month: Option<bool>,
    pub remind_filing: Option<bool>,
    pub remind_questions: Option<bool>,
    pub payslip_panel: Option<bool>,
    pub report_name: Option<String>,
    pub tax_number: Option<String>,
    pub sv_number: Option<String>,
    pub record_usage: Option<bool>,
}

impl Settings {
    pub fn apply(&mut self, patch: SettingsPatch) {
        if let Some(language) = patch.language {
            self.language = language;
        }
        if let Some(appearance) = patch.appearance {
            self.appearance = appearance;
        }
        if let Some(accent) = patch.accent {
            self.accent = accent;
        }
        if let Some(show) = patch.show_original_currency {
            self.show_original_currency = show;
        }
        if let Some(hide) = patch.hide_own_transfers {
            self.hide_own_transfers = hide;
        }
        if let Some(transactions) = patch.transactions {
            self.transactions = transactions;
        }
        if let Some(on) = patch.home_office {
            self.home_office = on;
        }
        if let Some(days) = patch.archive_days {
            self.archive_days = days.max(1);
        }
        if let Some(reminder) = patch.default_reminder {
            self.default_reminder = reminder;
        }
        if let Some(on) = patch.remind_price_changes {
            self.remind_price_changes = on;
        }
        if let Some(days) = patch.import_after_days {
            self.import_after_days = days.max(1);
        }
        if let Some(on) = patch.remind_gaps {
            self.remind_gaps = on;
        }
        if let Some(on) = patch.remind_month {
            self.remind_month = on;
        }
        if let Some(on) = patch.remind_filing {
            self.remind_filing = on;
        }
        if let Some(on) = patch.remind_questions {
            self.remind_questions = on;
        }
        if let Some(open) = patch.payslip_panel {
            self.payslip_panel = open;
        }
        if let Some(name) = patch.report_name {
            self.report_name = name.trim().to_string();
        }
        if let Some(number) = patch.tax_number {
            self.tax_number = number.trim().to_string();
        }
        if let Some(number) = patch.sv_number {
            self.sv_number = number.trim().to_string();
        }
        if let Some(on) = patch.record_usage {
            self.record_usage = on;
        }
    }

    pub fn number_format(&self) -> NumberFormat {
        self.language.number_format()
    }

    pub fn report_owner(&self) -> ReportOwner {
        ReportOwner {
            name: self.report_name.clone(),
            tax_number: self.tax_number.clone(),
            sv_number: self.sv_number.clone(),
        }
    }
}

/// Who the tax year report is about; empty fields are left off.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReportOwner {
    pub name: String,
    pub tax_number: String,
    pub sv_number: String,
}

impl ReportOwner {
    /// The cover's line under the name: `Steuernummer 12 345/6789 · SV-Nummer 1234 010180`.
    pub fn numbers(&self) -> Option<String> {
        join(&[
            ("Steuernummer ", &self.tax_number),
            ("SV-Nummer ", &self.sv_number),
        ])
    }

    /// Who every page's footer names: `Max Muster · Steuernr 12 345/6789 · SV-Nr 1234 010180`.
    pub fn footer(&self) -> Option<String> {
        let fields: Vec<String> = self
            .footer_fields()
            .iter()
            .map(|(label, value)| format!("{label}{value}"))
            .collect();
        (!fields.is_empty()).then(|| fields.join(" · "))
    }

    /// The filled fields of [`Self::footer`], each as its label and its value.
    pub fn footer_fields(&self) -> Vec<(&'static str, &str)> {
        [
            ("", &self.name),
            ("Steuernr ", &self.tax_number),
            ("SV-Nr ", &self.sv_number),
        ]
        .into_iter()
        .filter(|(_, value)| !value.is_empty())
        .map(|(label, value)| (label, value.as_str()))
        .collect()
    }
}

/// The filled values, each after its prefix, joined by ` · `; None when all are empty.
fn join(parts: &[(&str, &String)]) -> Option<String> {
    let filled: Vec<String> = parts
        .iter()
        .filter(|(_, value)| !value.is_empty())
        .map(|(prefix, value)| format!("{prefix}{value}"))
        .collect();
    (!filled.is_empty()).then(|| filled.join(" · "))
}

/// The settings the whole app shares, whichever profile is open; every other one belongs to the profile.
const APP_WIDE: [&str; 3] = ["language", "appearance", "accent"];

type Fields = serde_json::Map<String, Value>;

/// The language in the app folder's settings, before a profile is open. Read only: it runs before logging,
/// so a broken file is left for `SettingsStore::open_reported` to move aside and report.
pub fn app_language(config_dir: &Path) -> Language {
    JsonFile::read_only(config_dir.join(FILE_NAME))
        .load::<Fields>()
        .remove("language")
        .and_then(|value| serde_json::from_value(value).ok())
        .unwrap_or_default()
}

/// Whether the profile in `profile_dir` asks for home office days, read where only its database is at hand.
pub fn asks_home_office(profile_dir: &Path) -> bool {
    settings_from(JsonFile::new(profile_dir.join(FILE_NAME)).load::<Fields>()).home_office
}

/// The settings from `fields`; a value that doesn't fit keeps its default, and the others stay.
fn settings_from(fields: Fields) -> Settings {
    let mut kept = fields_of(&Settings::default());
    for (key, value) in fields {
        let mut candidate = kept.clone();
        candidate.insert(key.clone(), value);
        match serde_json::from_value::<Settings>(Value::Object(candidate.clone())) {
            Ok(_) => kept = candidate,
            Err(_) => {
                log::warn!("The setting {key} has a value Hamster doesn't know; using its default")
            }
        }
    }
    serde_json::from_value(Value::Object(kept)).unwrap_or_default()
}

fn fields_of(settings: &Settings) -> Fields {
    match serde_json::to_value(settings) {
        Ok(Value::Object(fields)) => fields,
        _ => Fields::new(),
    }
}

fn is_app_wide(key: &str) -> bool {
    APP_WIDE.contains(&key)
}

/// The two settings files and their current value; every change is saved before it is answered.
pub struct SettingsStore {
    app: JsonFile,
    /// The open profile's file; a profile switch replaces it.
    profile: Mutex<JsonFile>,
    current: Mutex<Settings>,
}

/// The app-wide fields from `app`, every other one from `profile`; true when either file was broken and moved
/// aside, so its settings start over.
fn merged(app: &JsonFile, profile: &JsonFile) -> (Settings, bool) {
    let (profile_fields, profile_loaded) = profile.load_reported::<Fields>();
    let (app_fields, app_loaded) = app.load_reported::<Fields>();
    let mut fields = profile_fields.unwrap_or_default();
    fields.retain(|key, _| !is_app_wide(key));
    fields.extend(
        app_fields
            .unwrap_or_default()
            .into_iter()
            .filter(|(key, _)| is_app_wide(key)),
    );
    let moved_aside = [profile_loaded, app_loaded]
        .iter()
        .any(|loaded| matches!(loaded, Loaded::MovedAside { .. }));
    (settings_from(fields), moved_aside)
}

impl SettingsStore {
    pub fn open(app: JsonFile, profile: JsonFile) -> Self {
        Self::open_reported(app, profile).0
    }

    /// [`open`](Self::open), and whether a broken file was moved aside.
    pub fn open_reported(app: JsonFile, profile: JsonFile) -> (Self, bool) {
        let (current, moved_aside) = merged(&app, &profile);
        let store = Self {
            app,
            profile: Mutex::new(profile),
            current: Mutex::new(current),
        };
        (store, moved_aside)
    }

    /// Reads the profile half from another profile's file; the app-wide half stays.
    /// True when the profile's file was broken and moved aside.
    pub fn open_profile(&self, profile: JsonFile) -> bool {
        let mut current = self.current.lock_unpoisoned();
        let (settings, moved_aside) = merged(&self.app, &profile);
        *current = settings;
        *self.profile.lock_unpoisoned() = profile;
        moved_aside
    }

    fn save(&self, settings: &Settings) -> AppResult<()> {
        let (app, profile): (Fields, Fields) = fields_of(settings)
            .into_iter()
            .partition(|(key, _)| is_app_wide(key));
        self.app.save(&app)?;
        self.profile.lock_unpoisoned().save(&profile)?;
        Ok(())
    }

    pub fn get(&self) -> Settings {
        self.current.lock_unpoisoned().clone()
    }

    pub fn update(&self, patch: SettingsPatch) -> AppResult<Settings> {
        let mut current = self.current.lock_unpoisoned();
        let mut next = current.clone();
        next.apply(patch);
        self.save(&next)?;
        *current = next.clone();
        Ok(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::temp_config_dir;
    use serde_json::json;

    fn store_in(dir: &tempfile::TempDir) -> SettingsStore {
        SettingsStore::open(app_file(dir), profile_file(dir))
    }

    fn app_file(dir: &tempfile::TempDir) -> JsonFile {
        JsonFile::new(dir.path().join(FILE_NAME))
    }

    fn profile_file(dir: &tempfile::TempDir) -> JsonFile {
        JsonFile::new(dir.path().join("profile").join(FILE_NAME))
    }

    fn read_json(file: &JsonFile) -> serde_json::Value {
        serde_json::from_slice(&std::fs::read(file.path()).unwrap()).unwrap()
    }

    fn write_json(file: &JsonFile, value: serde_json::Value) {
        std::fs::create_dir_all(file.path().parent().unwrap()).unwrap();
        std::fs::write(file.path(), value.to_string()).unwrap();
    }

    #[test]
    fn defaults_are_system_look_original_currency_shown_own_transfers_hidden_and_all_reminders_on()
    {
        assert_eq!(
            serde_json::to_value(Settings::default()).unwrap(),
            json!({
                "language": "en",
                "appearance": "system",
                "accent": "system",
                "showOriginalCurrency": true,
                "hideOwnTransfers": true,
                "transactions": true,
                "homeOffice": true,
                "archiveDays": 7,
                "defaultReminder": "three_days",
                "remindPriceChanges": true,
                "importAfterDays": 30,
                "remindGaps": true,
                "remindMonth": true,
                "remindFiling": true,
                "remindQuestions": true,
                "payslipPanel": false,
                "reportName": "",
                "taxNumber": "",
                "svNumber": "",
                "recordUsage": true
            })
        );
    }

    #[test]
    fn the_usage_log_records_by_default_and_when_the_file_lacks_the_field() {
        assert!(Settings::default().record_usage);

        let dir = temp_config_dir();
        write_json(&profile_file(&dir), json!({ "archiveDays": 3 }));
        assert!(store_in(&dir).get().record_usage);
    }

    #[test]
    fn the_usage_log_can_be_switched_off_and_the_store_keeps_it() {
        let dir = temp_config_dir();
        let updated = store_in(&dir)
            .update(SettingsPatch {
                record_usage: Some(false),
                ..SettingsPatch::default()
            })
            .unwrap();
        assert!(!updated.record_usage);
        assert!(!store_in(&dir).get().record_usage);

        let kept = store_in(&dir)
            .update(SettingsPatch {
                archive_days: Some(10),
                ..SettingsPatch::default()
            })
            .unwrap();
        assert!(!kept.record_usage);
    }

    #[test]
    fn a_patch_reads_record_usage_in_camel_case() {
        let patch: SettingsPatch = serde_json::from_value(json!({ "recordUsage": false })).unwrap();
        assert_eq!(patch.record_usage, Some(false));
    }

    #[test]
    fn import_after_days_are_patched_with_a_minimum_of_one_day_and_survive_reopening() {
        for (days, expected) in [(45, 45), (1, 1), (0, 1)] {
            let dir = temp_config_dir();
            let updated = store_in(&dir)
                .update(SettingsPatch {
                    import_after_days: Some(days),
                    ..SettingsPatch::default()
                })
                .unwrap();

            assert_eq!(updated.import_after_days, expected, "{days}");
            assert_eq!(store_in(&dir).get().import_after_days, expected, "{days}");
        }
    }

    #[test]
    fn the_reminder_settings_are_patched_one_by_one_and_survive_reopening() {
        let dir = temp_config_dir();
        store_in(&dir)
            .update(SettingsPatch {
                default_reminder: Some(Reminder::OneWeek),
                remind_price_changes: Some(false),
                remind_gaps: Some(false),
                remind_month: Some(false),
                remind_filing: Some(false),
                remind_questions: Some(false),
                ..SettingsPatch::default()
            })
            .unwrap();

        assert_eq!(
            store_in(&dir).get(),
            Settings {
                default_reminder: Reminder::OneWeek,
                remind_price_changes: false,
                remind_gaps: false,
                remind_month: false,
                remind_filing: false,
                remind_questions: false,
                ..Settings::default()
            }
        );
    }

    #[test]
    fn a_patch_reads_the_reminder_fields_in_camel_case() {
        let patch: SettingsPatch = serde_json::from_value(json!({
            "defaultReminder": "one_day",
            "remindPriceChanges": false,
            "importAfterDays": 10,
            "remindGaps": false,
            "remindMonth": false,
            "remindFiling": false,
            "remindQuestions": false
        }))
        .unwrap();

        assert_eq!(patch.default_reminder, Some(Reminder::OneDay));
        assert_eq!(patch.remind_price_changes, Some(false));
        assert_eq!(patch.import_after_days, Some(10));
        assert_eq!(patch.remind_gaps, Some(false));
        assert_eq!(patch.remind_month, Some(false));
        assert_eq!(patch.remind_filing, Some(false));
        assert_eq!(patch.remind_questions, Some(false));
    }

    #[test]
    fn an_old_settings_file_without_reminder_fields_loads_their_defaults() {
        let dir = temp_config_dir();
        write_json(&app_file(&dir), json!({ "appearance": "dark" }));

        let settings = store_in(&dir).get();
        assert_eq!(settings.default_reminder, Reminder::ThreeDays);
        assert_eq!(settings.import_after_days, 30);
        assert!(settings.remind_price_changes);
        assert!(settings.remind_gaps);
        assert!(settings.remind_month);
        assert!(settings.remind_filing);
        assert!(settings.remind_questions);
    }

    #[test]
    fn archive_days_are_patched_with_a_minimum_of_one_day_and_survive_reopening() {
        for (days, expected) in [(14, 14), (1, 1), (0, 1)] {
            let dir = temp_config_dir();
            let updated = store_in(&dir)
                .update(SettingsPatch {
                    archive_days: Some(days),
                    ..SettingsPatch::default()
                })
                .unwrap();

            assert_eq!(updated.archive_days, expected, "{days}");
            assert_eq!(store_in(&dir).get().archive_days, expected, "{days}");
        }
    }

    #[test]
    fn the_transactions_switch_is_patched_in_the_profile_file_and_survives_reopening() {
        let dir = temp_config_dir();
        let updated = store_in(&dir)
            .update(SettingsPatch {
                transactions: Some(false),
                ..SettingsPatch::default()
            })
            .unwrap();

        assert!(!updated.transactions);
        assert!(!store_in(&dir).get().transactions);
        assert_eq!(read_json(&profile_file(&dir))["transactions"], json!(false));
        assert_eq!(read_json(&app_file(&dir)).get("transactions"), None);
    }

    #[test]
    fn a_patch_without_transactions_keeps_the_switch() {
        let mut settings = Settings {
            transactions: false,
            ..Settings::default()
        };

        settings.apply(SettingsPatch::default());
        assert!(!settings.transactions);

        settings.apply(SettingsPatch {
            transactions: Some(true),
            ..SettingsPatch::default()
        });
        assert!(settings.transactions);
    }

    #[test]
    fn an_old_settings_file_without_transactions_loads_it_as_true() {
        let dir = temp_config_dir();
        write_json(&profile_file(&dir), json!({ "archiveDays": 3 }));

        assert!(store_in(&dir).get().transactions);
    }

    #[test]
    fn a_patch_reads_transactions_in_camel_case() {
        let patch: SettingsPatch =
            serde_json::from_value(json!({ "transactions": false })).unwrap();
        assert_eq!(patch.transactions, Some(false));
    }

    #[test]
    fn the_home_office_switch_is_patched_in_the_profile_file_and_survives_reopening() {
        let dir = temp_config_dir();
        let updated = store_in(&dir)
            .update(SettingsPatch {
                home_office: Some(false),
                ..SettingsPatch::default()
            })
            .unwrap();

        assert!(!updated.home_office);
        assert!(!store_in(&dir).get().home_office);
        assert_eq!(read_json(&profile_file(&dir))["homeOffice"], json!(false));
        assert_eq!(read_json(&app_file(&dir)).get("homeOffice"), None);
    }

    #[test]
    fn a_patch_without_home_office_keeps_the_switch() {
        let mut settings = Settings {
            home_office: false,
            ..Settings::default()
        };

        settings.apply(SettingsPatch::default());
        assert!(!settings.home_office);

        settings.apply(SettingsPatch {
            home_office: Some(true),
            ..SettingsPatch::default()
        });
        assert!(settings.home_office);
    }

    #[test]
    fn an_old_settings_file_without_home_office_loads_it_as_true() {
        let dir = temp_config_dir();
        write_json(&profile_file(&dir), json!({ "archiveDays": 3 }));

        assert!(store_in(&dir).get().home_office);
    }

    #[test]
    fn a_patch_reads_home_office_in_camel_case() {
        let patch: SettingsPatch = serde_json::from_value(json!({ "homeOffice": false })).unwrap();
        assert_eq!(patch.home_office, Some(false));
    }

    #[test]
    fn a_profile_asks_for_home_office_days_without_a_settings_file_or_field() {
        let dir = temp_config_dir();
        assert!(asks_home_office(dir.path()));

        write_json(&app_file(&dir), json!({ "archiveDays": 3 }));
        assert!(asks_home_office(dir.path()));
    }

    #[test]
    fn a_profile_asks_for_home_office_days_only_while_its_file_says_so() {
        for (value, expected) in [(true, true), (false, false)] {
            let dir = temp_config_dir();
            write_json(&app_file(&dir), json!({ "homeOffice": value }));

            assert_eq!(asks_home_office(dir.path()), expected, "{value}");
        }
    }

    #[test]
    fn an_old_settings_file_without_archive_days_loads_seven() {
        let dir = temp_config_dir();
        std::fs::write(dir.path().join(FILE_NAME), r#"{"accent":"teal"}"#).unwrap();

        assert_eq!(store_in(&dir).get().archive_days, 7);
    }

    #[test]
    fn a_patch_reads_archive_days_in_camel_case() {
        let patch: SettingsPatch = serde_json::from_value(json!({ "archiveDays": 30 })).unwrap();
        assert_eq!(patch.archive_days, Some(30));
    }

    #[test]
    fn an_old_settings_file_without_hide_own_transfers_loads_it_as_true() {
        let dir = temp_config_dir();
        write_json(&app_file(&dir), json!({ "appearance": "dark" }));
        write_json(
            &profile_file(&dir),
            json!({ "showOriginalCurrency": false }),
        );

        let settings = store_in(&dir).get();
        assert!(settings.hide_own_transfers);
        assert_eq!(settings.appearance, Appearance::Dark);
        assert!(!settings.show_original_currency);
    }

    #[test]
    fn hide_own_transfers_can_be_patched_and_survives_reopening() {
        let dir = temp_config_dir();
        let updated = store_in(&dir)
            .update(SettingsPatch {
                hide_own_transfers: Some(false),
                ..SettingsPatch::default()
            })
            .unwrap();
        assert!(!updated.hide_own_transfers);
        assert!(!store_in(&dir).get().hide_own_transfers);

        let patch: SettingsPatch =
            serde_json::from_value(json!({ "hideOwnTransfers": true })).unwrap();
        assert_eq!(patch.hide_own_transfers, Some(true));
    }

    #[test]
    fn the_language_serializes_in_snake_case() {
        for (language, text) in [(Language::En, "en"), (Language::De, "de")] {
            assert_eq!(serde_json::to_value(language).unwrap(), json!(text));
            assert_eq!(
                serde_json::from_value::<Language>(json!(text)).unwrap(),
                language
            );
        }
    }

    #[test]
    fn the_language_can_be_patched_and_survives_reopening() {
        let dir = temp_config_dir();
        let updated = store_in(&dir)
            .update(SettingsPatch {
                language: Some(Language::De),
                ..SettingsPatch::default()
            })
            .unwrap();
        assert_eq!(updated.language, Language::De);
        assert_eq!(store_in(&dir).get().language, Language::De);

        let patch: SettingsPatch = serde_json::from_value(json!({ "language": "de" })).unwrap();
        assert_eq!(patch.language, Some(Language::De));
    }

    #[test]
    fn a_patch_without_language_keeps_the_chosen_language() {
        let mut settings = Settings {
            language: Language::De,
            ..Settings::default()
        };
        settings.apply(SettingsPatch {
            archive_days: Some(3),
            ..SettingsPatch::default()
        });
        assert_eq!(settings.language, Language::De);
    }

    #[test]
    fn an_old_settings_file_without_language_loads_english() {
        let dir = temp_config_dir();
        std::fs::write(dir.path().join(FILE_NAME), r#"{"appearance":"dark"}"#).unwrap();

        assert_eq!(store_in(&dir).get().language, Language::En);
    }

    #[test]
    fn a_missing_file_gives_the_defaults() {
        let dir = temp_config_dir();
        assert_eq!(store_in(&dir).get(), Settings::default());
    }

    #[test]
    fn an_old_file_with_fewer_fields_fills_the_rest_with_defaults() {
        let dir = temp_config_dir();
        std::fs::write(dir.path().join(FILE_NAME), r#"{"accent":"teal"}"#).unwrap();

        assert_eq!(
            store_in(&dir).get(),
            Settings {
                accent: Accent::Teal,
                ..Settings::default()
            }
        );
    }

    #[test]
    fn an_unknown_value_resets_only_its_own_field_and_keeps_the_valid_ones() {
        let dir = temp_config_dir();
        write_json(
            &app_file(&dir),
            json!({ "accent": "chartreuse", "language": "de" }),
        );
        write_json(
            &profile_file(&dir),
            json!({ "defaultReminder": "someday", "archiveDays": 14 }),
        );

        assert_eq!(
            store_in(&dir).get(),
            Settings {
                language: Language::De,
                archive_days: 14,
                ..Settings::default()
            }
        );
    }

    #[test]
    fn an_update_writes_the_app_wide_fields_only_to_the_app_file_and_the_rest_only_to_the_profile_file()
     {
        let dir = temp_config_dir();

        store_in(&dir)
            .update(SettingsPatch {
                language: Some(Language::De),
                appearance: Some(Appearance::Dark),
                accent: Some(Accent::Teal),
                archive_days: Some(14),
                ..SettingsPatch::default()
            })
            .unwrap();

        assert_eq!(
            read_json(&app_file(&dir)),
            json!({
                "language": "de",
                "appearance": "dark",
                "accent": "teal"
            })
        );
        assert_eq!(
            read_json(&profile_file(&dir)),
            json!({
                "showOriginalCurrency": true,
                "hideOwnTransfers": true,
                "transactions": true,
                "homeOffice": true,
                "archiveDays": 14,
                "defaultReminder": "three_days",
                "remindPriceChanges": true,
                "importAfterDays": 30,
                "remindGaps": true,
                "remindMonth": true,
                "remindFiling": true,
                "remindQuestions": true,
                "payslipPanel": false,
                "reportName": "",
                "taxNumber": "",
                "svNumber": "",
                "recordUsage": true
            })
        );
    }

    #[test]
    fn opening_takes_the_app_wide_fields_from_the_app_file_and_the_rest_from_the_profile_file() {
        let dir = temp_config_dir();
        write_json(
            &app_file(&dir),
            json!({ "language": "de", "accent": "red", "archiveDays": 99 }),
        );
        write_json(
            &profile_file(&dir),
            json!({
                "language": "en",
                "appearance": "light",
                "accent": "blue",
                "archiveDays": 3,
                "payslipPanel": true
            }),
        );

        assert_eq!(
            store_in(&dir).get(),
            Settings {
                language: Language::De,
                accent: Accent::Red,
                archive_days: 3,
                payslip_panel: true,
                ..Settings::default()
            }
        );
    }

    #[test]
    fn app_language_reads_the_language_from_the_app_folders_file() {
        let dir = temp_config_dir();
        write_json(
            &app_file(&dir),
            json!({ "language": "de", "accent": "teal" }),
        );

        assert_eq!(app_language(dir.path()), Language::De);
    }

    #[test]
    fn app_language_is_english_when_the_file_is_missing() {
        let dir = temp_config_dir();

        assert_eq!(app_language(dir.path()), Language::En);
    }

    fn write_broken(file: &JsonFile) {
        std::fs::create_dir_all(file.path().parent().unwrap()).unwrap();
        std::fs::write(file.path(), "{ not json").unwrap();
    }

    fn open_reported_in(dir: &tempfile::TempDir) -> (Settings, bool) {
        let (store, moved_aside) = SettingsStore::open_reported(app_file(dir), profile_file(dir));
        (store.get(), moved_aside)
    }

    #[test]
    fn opening_reports_a_broken_app_file_and_starts_it_at_the_defaults() {
        let dir = temp_config_dir();
        write_broken(&app_file(&dir));
        write_json(&profile_file(&dir), json!({ "archiveDays": 3 }));

        let (settings, moved_aside) = open_reported_in(&dir);

        assert!(moved_aside);
        assert_eq!(
            settings,
            Settings {
                archive_days: 3,
                ..Settings::default()
            }
        );
    }

    #[test]
    fn opening_reports_a_broken_profile_file_and_starts_it_at_the_defaults() {
        let dir = temp_config_dir();
        write_json(&app_file(&dir), json!({ "language": "de" }));
        write_broken(&profile_file(&dir));

        let (settings, moved_aside) = open_reported_in(&dir);

        assert!(moved_aside);
        assert_eq!(
            settings,
            Settings {
                language: Language::De,
                ..Settings::default()
            }
        );
    }

    #[test]
    fn opening_reports_nothing_for_good_or_missing_files() {
        let missing = temp_config_dir();
        assert_eq!(open_reported_in(&missing), (Settings::default(), false));

        let good = temp_config_dir();
        write_json(&app_file(&good), json!({ "accent": "teal" }));
        write_json(&profile_file(&good), json!({ "archiveDays": 3 }));
        let (settings, moved_aside) = open_reported_in(&good);
        assert!(!moved_aside);
        assert_eq!(settings.accent, Accent::Teal);
        assert_eq!(settings.archive_days, 3);
    }

    #[test]
    fn opening_another_profile_reports_whether_its_file_was_broken() {
        let dir = temp_config_dir();
        let store = store_in(&dir);
        let broken = JsonFile::new(dir.path().join("broken").join(FILE_NAME));
        write_broken(&broken);
        let good = JsonFile::new(dir.path().join("good").join(FILE_NAME));
        write_json(&good, json!({ "archiveDays": 3 }));
        let missing = JsonFile::new(dir.path().join("missing").join(FILE_NAME));

        assert!(store.open_profile(broken));
        assert_eq!(store.get(), Settings::default());
        assert!(!store.open_profile(good));
        assert_eq!(store.get().archive_days, 3);
        assert!(!store.open_profile(missing));
    }

    #[test]
    fn app_language_is_english_for_a_broken_file_and_leaves_it_for_opening_to_report() {
        let dir = temp_config_dir();
        write_broken(&app_file(&dir));

        assert_eq!(app_language(dir.path()), Language::En);

        assert_eq!(
            std::fs::read_to_string(dir.path().join(FILE_NAME)).unwrap(),
            "{ not json"
        );
        let names: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, [FILE_NAME]);
        assert!(open_reported_in(&dir).1);
    }

    #[test]
    fn update_changes_only_the_patched_fields_and_returns_the_new_settings() {
        let dir = temp_config_dir();
        let store = store_in(&dir);

        let first = store
            .update(SettingsPatch {
                appearance: Some(Appearance::Dark),
                show_original_currency: Some(false),
                ..SettingsPatch::default()
            })
            .unwrap();
        let expected = Settings {
            appearance: Appearance::Dark,
            show_original_currency: false,
            ..Settings::default()
        };
        assert_eq!(first, expected);
        assert_eq!(store.get(), expected);

        let second = store
            .update(SettingsPatch {
                accent: Some(Accent::Teal),
                ..SettingsPatch::default()
            })
            .unwrap();
        assert_eq!(
            second,
            Settings {
                accent: Accent::Teal,
                ..expected
            }
        );
    }

    #[test]
    fn opening_another_profile_reads_its_fields_and_keeps_the_app_wide_ones() {
        let dir = temp_config_dir();
        write_json(
            &app_file(&dir),
            json!({ "accent": "teal", "language": "de" }),
        );
        write_json(&profile_file(&dir), json!({ "archiveDays": 3 }));
        let other = JsonFile::new(dir.path().join("other").join(FILE_NAME));
        write_json(
            &other,
            json!({ "archiveDays": 5, "accent": "red", "remindGaps": false }),
        );
        let store = store_in(&dir);
        assert_eq!(store.get().archive_days, 3);

        store.open_profile(other);

        assert_eq!(
            store.get(),
            Settings {
                accent: Accent::Teal,
                language: Language::De,
                archive_days: 5,
                remind_gaps: false,
                ..Settings::default()
            }
        );
    }

    #[test]
    fn an_update_after_opening_another_profile_writes_its_fields_to_the_new_file_only() {
        let dir = temp_config_dir();
        write_json(&profile_file(&dir), json!({ "archiveDays": 3 }));
        let other = JsonFile::new(dir.path().join("other").join(FILE_NAME));
        write_json(&other, json!({ "archiveDays": 5 }));
        let store = store_in(&dir);
        store.open_profile(JsonFile::new(other.path().to_path_buf()));

        store
            .update(SettingsPatch {
                archive_days: Some(11),
                accent: Some(Accent::Indigo),
                ..SettingsPatch::default()
            })
            .unwrap();

        assert_eq!(read_json(&other)["archiveDays"], json!(11));
        assert_eq!(read_json(&other).get("accent"), None);
        assert_eq!(read_json(&profile_file(&dir))["archiveDays"], json!(3));
        assert_eq!(read_json(&app_file(&dir))["accent"], json!("indigo"));
    }

    #[test]
    fn an_empty_patch_changes_nothing() {
        let dir = temp_config_dir();
        let store = store_in(&dir);
        assert_eq!(
            store.update(SettingsPatch::default()).unwrap(),
            Settings::default()
        );
    }

    #[test]
    fn updates_survive_reopening_the_file() {
        let dir = temp_config_dir();
        store_in(&dir)
            .update(SettingsPatch {
                accent: Some(Accent::Graphite),
                language: Some(Language::De),
                ..SettingsPatch::default()
            })
            .unwrap();

        assert_eq!(
            store_in(&dir).get(),
            Settings {
                accent: Accent::Graphite,
                language: Language::De,
                ..Settings::default()
            }
        );
    }

    #[test]
    fn the_number_format_follows_the_language_and_a_language_patch() {
        let dir = temp_config_dir();
        let store = store_in(&dir);
        assert_eq!(store.get().number_format(), NumberFormat::DotDecimal);

        let german = store
            .update(SettingsPatch {
                language: Some(Language::De),
                ..SettingsPatch::default()
            })
            .unwrap();
        assert_eq!(german.number_format(), NumberFormat::CommaDecimal);
        assert_eq!(
            store_in(&dir).get().number_format(),
            NumberFormat::CommaDecimal
        );

        let english = store
            .update(SettingsPatch {
                language: Some(Language::En),
                ..SettingsPatch::default()
            })
            .unwrap();
        assert_eq!(english.number_format(), NumberFormat::DotDecimal);
    }

    #[test]
    fn an_old_file_with_a_number_format_still_loads_and_the_format_follows_the_language() {
        let dir = temp_config_dir();
        write_json(
            &app_file(&dir),
            json!({ "accent": "teal", "numberFormat": "comma_decimal" }),
        );
        write_json(
            &profile_file(&dir),
            json!({ "archiveDays": 3, "numberFormat": "comma_decimal" }),
        );

        let settings = store_in(&dir).get();

        assert_eq!(
            settings,
            Settings {
                accent: Accent::Teal,
                archive_days: 3,
                ..Settings::default()
            }
        );
        assert_eq!(settings.number_format(), NumberFormat::DotDecimal);
    }

    #[test]
    fn the_payslip_panel_starts_closed_can_be_patched_and_survives_reopening() {
        let dir = temp_config_dir();
        assert!(!store_in(&dir).get().payslip_panel);

        let opened = store_in(&dir)
            .update(SettingsPatch {
                payslip_panel: Some(true),
                ..SettingsPatch::default()
            })
            .unwrap();
        assert!(opened.payslip_panel);
        assert!(store_in(&dir).get().payslip_panel);

        let unchanged = store_in(&dir)
            .update(SettingsPatch {
                archive_days: Some(3),
                ..SettingsPatch::default()
            })
            .unwrap();
        assert!(unchanged.payslip_panel);

        let patch: SettingsPatch =
            serde_json::from_value(json!({ "payslipPanel": false })).unwrap();
        assert_eq!(patch.payslip_panel, Some(false));
    }

    fn owner_of(name: &str, tax: &str, sv: &str) -> ReportOwner {
        Settings {
            report_name: name.into(),
            tax_number: tax.into(),
            sv_number: sv.into(),
            ..Settings::default()
        }
        .report_owner()
    }

    #[test]
    fn the_report_name_and_numbers_start_empty() {
        let settings = Settings::default();

        assert_eq!(settings.report_name, "");
        assert_eq!(settings.tax_number, "");
        assert_eq!(settings.sv_number, "");
        assert_eq!(settings.report_owner(), ReportOwner::default());
    }

    #[test]
    fn the_report_name_and_numbers_are_trimmed_when_applied() {
        let mut settings = Settings::default();

        settings.apply(SettingsPatch {
            report_name: Some("  Max Muster \n".into()),
            tax_number: Some("\t12 345/6789  ".into()),
            sv_number: Some(" 1234 010180\t".into()),
            ..SettingsPatch::default()
        });

        assert_eq!(settings.report_name, "Max Muster");
        assert_eq!(settings.tax_number, "12 345/6789");
        assert_eq!(settings.sv_number, "1234 010180");
    }

    #[test]
    fn a_blank_report_name_clears_it_and_a_patch_without_it_keeps_it() {
        let mut settings = Settings {
            report_name: "Max Muster".into(),
            tax_number: "12 345/6789".into(),
            sv_number: "1234 010180".into(),
            ..Settings::default()
        };

        settings.apply(SettingsPatch {
            archive_days: Some(3),
            ..SettingsPatch::default()
        });
        assert_eq!(settings.report_name, "Max Muster");
        assert_eq!(settings.tax_number, "12 345/6789");
        assert_eq!(settings.sv_number, "1234 010180");

        settings.apply(SettingsPatch {
            report_name: Some("   ".into()),
            sv_number: Some("  ".into()),
            ..SettingsPatch::default()
        });
        assert_eq!(settings.report_name, "");
        assert_eq!(settings.tax_number, "12 345/6789");
        assert_eq!(settings.sv_number, "");
    }

    #[test]
    fn the_cover_numbers_line_lists_the_filled_numbers_only() {
        for (tax, sv, expected) in [
            ("", "", None),
            ("12 345/6789", "", Some("Steuernummer 12 345/6789")),
            ("", "1234 010180", Some("SV-Nummer 1234 010180")),
            (
                "12 345/6789",
                "1234 010180",
                Some("Steuernummer 12 345/6789 · SV-Nummer 1234 010180"),
            ),
        ] {
            assert_eq!(
                owner_of("Max Muster", tax, sv).numbers().as_deref(),
                expected,
                "{tax:?} {sv:?}"
            );
        }
    }

    #[test]
    fn the_footer_names_the_owner_by_the_filled_fields_only() {
        for (name, tax, sv, expected) in [
            ("", "", "", None),
            ("Max Muster", "", "", Some("Max Muster")),
            ("", "12 345/6789", "", Some("Steuernr 12 345/6789")),
            ("", "", "1234 010180", Some("SV-Nr 1234 010180")),
            (
                "",
                "12 345/6789",
                "1234 010180",
                Some("Steuernr 12 345/6789 · SV-Nr 1234 010180"),
            ),
            (
                "Max Muster",
                "",
                "1234 010180",
                Some("Max Muster · SV-Nr 1234 010180"),
            ),
            (
                "Max Muster",
                "12 345/6789",
                "1234 010180",
                Some("Max Muster · Steuernr 12 345/6789 · SV-Nr 1234 010180"),
            ),
        ] {
            assert_eq!(
                owner_of(name, tax, sv).footer().as_deref(),
                expected,
                "{name:?} {tax:?} {sv:?}"
            );
        }
    }

    #[test]
    fn the_footer_fields_pair_each_filled_value_with_its_label() {
        for (name, tax, sv, expected) in [
            ("", "", "", vec![]),
            ("Max Muster", "", "", vec![("", "Max Muster")]),
            ("", "12 345/6789", "", vec![("Steuernr ", "12 345/6789")]),
            ("", "", "1234 010180", vec![("SV-Nr ", "1234 010180")]),
            (
                "Max Muster",
                "12 345/6789",
                "1234 010180",
                vec![
                    ("", "Max Muster"),
                    ("Steuernr ", "12 345/6789"),
                    ("SV-Nr ", "1234 010180"),
                ],
            ),
        ] {
            assert_eq!(
                owner_of(name, tax, sv).footer_fields(),
                expected,
                "{name:?} {tax:?} {sv:?}"
            );
        }
    }

    #[test]
    fn the_report_name_and_numbers_belong_to_the_profile_not_the_app() {
        let dir = temp_config_dir();

        store_in(&dir)
            .update(SettingsPatch {
                report_name: Some("Max Muster".into()),
                tax_number: Some("12 345/6789".into()),
                sv_number: Some("1234 010180".into()),
                ..SettingsPatch::default()
            })
            .unwrap();

        let app = read_json(&app_file(&dir));
        assert_eq!(app.get("reportName"), None);
        assert_eq!(app.get("taxNumber"), None);
        assert_eq!(app.get("svNumber"), None);
        let profile = read_json(&profile_file(&dir));
        assert_eq!(profile["reportName"], json!("Max Muster"));
        assert_eq!(profile["taxNumber"], json!("12 345/6789"));
        assert_eq!(profile["svNumber"], json!("1234 010180"));
        assert_eq!(
            store_in(&dir).get().report_owner(),
            ReportOwner {
                name: "Max Muster".into(),
                tax_number: "12 345/6789".into(),
                sv_number: "1234 010180".into(),
            }
        );
    }

    #[test]
    fn an_old_settings_file_without_the_payslip_panel_loads_it_closed() {
        let dir = temp_config_dir();
        std::fs::write(dir.path().join(FILE_NAME), r#"{"accent":"teal"}"#).unwrap();

        assert!(!store_in(&dir).get().payslip_panel);
    }

    #[test]
    fn a_patch_reads_its_fields_in_camel_case_and_leaves_absent_ones_out() {
        let patch: SettingsPatch = serde_json::from_value(json!({ "language": "de" })).unwrap();
        assert_eq!(patch.language, Some(Language::De));
        assert_eq!(patch.appearance, None);
        assert_eq!(patch.accent, None);
        assert_eq!(patch.show_original_currency, None);
    }
}
