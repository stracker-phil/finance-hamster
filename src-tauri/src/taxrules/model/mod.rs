//! A rules file as typed data (`rules.schema.json`). Unknown fields and rule types fail to parse, so a typo
//! never changes a result silently.

pub mod items;
pub mod questions;
pub mod rates;

#[cfg(test)]
mod items_tests;
#[cfg(test)]
mod rates_tests;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use self::items::{Counts, Item};
use self::questions::Question;
use self::rates::Rates;
use crate::i18n::lang;
use crate::settings::Language;

/// The German text when the app is German and the file has one, else the English text (ADR 0050).
fn shown<'a>(en: &'a str, de: Option<&'a String>) -> &'a str {
    match (lang(), de) {
        (Language::De, Some(de)) => de,
        _ => en,
    }
}

fn shown_opt<'a>(en: Option<&'a String>, de: Option<&'a String>) -> Option<&'a str> {
    match (lang(), de) {
        (Language::De, Some(de)) => Some(de),
        _ => en.map(String::as_str),
    }
}

/// Whole euro cents read from a JSON amount (`1000.00`); negative values and fractions of a cent are refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cents(pub i64);

impl<'de> Deserialize<'de> for Cents {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = f64::deserialize(deserializer)?;
        let cents = (value * 100.0).round();
        if value < 0.0 || (value * 100.0 - cents).abs() > 1e-6 || cents > i64::MAX as f64 {
            return Err(serde::de::Error::custom(crate::tr!(
                "{value} isn't an amount of at least 0 with at most two decimals",
                "{value} ist kein Betrag ab 0 mit höchstens zwei Nachkommastellen"
            )));
        }
        Ok(Cents(cents as i64))
    }
}

impl Serialize for Cents {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_f64(self.0 as f64 / 100.0)
    }
}

#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Ruleset {
    #[serde(rename = "$schema", default, skip_serializing_if = "Option::is_none")]
    pub schema: Option<String>,
    pub schema_version: u32,
    pub ruleset: String,
    pub year: i32,
    #[serde(default)]
    pub based_on: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub sources: Vec<SourceRef>,
    pub settings: YearSettings,
    #[serde(default)]
    pub useful_life: BTreeMap<String, u32>,
    #[serde(default)]
    pub rates: Rates,
    #[serde(default)]
    pub questions: Vec<Question>,
    pub sections: Vec<Section>,
    pub items: Vec<Item>,
}

#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SourceRef {
    pub label: String,
    #[serde(default)]
    pub url: Option<String>,
}

#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct YearSettings {
    pub gwg_limit: Cents,
    /// `MM-DD`.
    pub half_year_from: String,
    #[serde(default)]
    pub werbungskostenpauschale: Option<Cents>,
}

#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Section {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub de: Option<SectionDe>,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SectionDe {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

impl Section {
    pub fn display_name(&self) -> &str {
        shown(&self.name, self.de.as_ref().and_then(|d| d.name.as_ref()))
    }
}

fn default_true() -> bool {
    true
}

impl Ruleset {
    /// The web page the item `key` links to (`browser::web_url`).
    pub fn link_url(&self, key: &str) -> Option<&str> {
        self.items
            .iter()
            .find(|i| i.key == key)
            .and_then(|i| i.link.as_ref())
            .map(|l| l.url.as_str())
            .filter(|url| crate::platform::browser::web_url(url))
    }

    /// How the item `key` counts; Werbungskosten for a key the rules don't know.
    pub fn counts_of(&self, key: &str) -> Counts {
        self.items
            .iter()
            .find(|i| i.key == key)
            .map_or(Counts::Werbungskosten, |i| i.counts)
    }

    /// Rates and items marked `verified: false`; Settings shows the count until they are checked.
    pub fn unverified_count(&self) -> usize {
        let rates = self.rates.kilometergeld.iter().filter(|r| !r.verified);
        let tariff = self.rates.income_tax.iter().filter(|t| !t.verified);
        let items = self.items.iter().filter(|i| !i.verified);
        rates.count() + tariff.count() + items.count()
    }
}
