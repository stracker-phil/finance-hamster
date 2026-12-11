//! The items a rules file lists: their kind, how they count, their evidence, link and estimate rules.

use serde::{Deserialize, Serialize};

use super::questions::Ask;
use super::rates::Vehicle;
use super::{Cents, SourceRef, default_true, shown, shown_opt};

#[derive(Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ItemKind {
    Documents,
    Trips,
    Amount,
    ReportedByOthers,
}

/// How an item's amount lowers the tax beyond its Kennzahl, for the totals and the refund estimate (ADR 0108).
#[derive(Deserialize, Serialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Counts {
    /// Werbungskosten, which the Werbungskostenpauschale covers up to its amount.
    #[default]
    Werbungskosten,
    /// Lowers the income on top of the Werbungskostenpauschale, like the Pendlerpauschale.
    BesidesPauschale,
    /// Lowers the income tax itself, like the Pendlereuro; never part of the Werbungskosten total.
    TaxCredit,
}

fn is_werbungskosten(counts: &Counts) -> bool {
    *counts == Counts::Werbungskosten
}

/// A page to open from an item, such as the BMF Pendlerrechner.
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Link {
    pub label: String,
    /// `https://` only.
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub de: Option<LinkDe>,
}

#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct LinkDe {
    pub label: String,
}

impl Link {
    pub fn display_label(&self) -> &str {
        shown(&self.label, self.de.as_ref().map(|d| &d.label))
    }
}

#[derive(Deserialize, Serialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Evidence {
    #[default]
    Required,
    Optional,
    None,
}

#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Depreciation {
    pub asset_class: String,
}

#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Item {
    pub key: String,
    pub kz: String,
    /// The legal name, as FinanzOnline shows it.
    pub name: String,
    /// The plain name shown while recording; `name` when missing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// What belongs here, as examples ("Laptop, monitor, …").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub examples: Option<String>,
    pub section: String,
    pub kind: ItemKind,
    #[serde(default = "default_true")]
    pub visible: bool,
    /// Off in the Categories view of every year until the owner shows it (ADR 0108).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub starts_hidden: bool,
    #[serde(default, skip_serializing_if = "is_werbungskosten")]
    pub counts: Counts,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<Link>,
    #[serde(default)]
    pub evidence: Option<Evidence>,
    #[serde(default)]
    pub private_share: Option<u32>,
    #[serde(default)]
    pub depreciation: Option<Depreciation>,
    #[serde(default)]
    pub vehicle: Option<Vehicle>,
    #[serde(default)]
    pub estimate: Vec<EstimateRule>,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default = "default_true")]
    pub verified: bool,
    #[serde(default)]
    pub source: Option<SourceRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ask: Option<Ask>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub de: Option<ItemDe>,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ItemDe {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub examples: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl Item {
    pub fn display_name(&self) -> &str {
        shown(&self.name, self.de.as_ref().and_then(|d| d.name.as_ref()))
    }

    pub fn display_label(&self) -> &str {
        let de = self.de.as_ref();
        match self.label.as_ref() {
            Some(label) => shown(label, de.and_then(|d| d.label.as_ref())),
            None => self.display_name(),
        }
    }

    /// The examples; older files that predate them fall back to their year check hint.
    pub fn display_examples(&self) -> Option<&str> {
        let de = self.de.as_ref();
        shown_opt(self.examples.as_ref(), de.and_then(|d| d.examples.as_ref()))
            .or_else(|| self.ask.as_ref().and_then(Ask::display_hint))
    }

    pub fn display_note(&self) -> Option<&str> {
        shown_opt(
            self.note.as_ref(),
            self.de.as_ref().and_then(|d| d.note.as_ref()),
        )
    }

    /// What the entry needs before it counts; information-only items never need a PDF.
    pub fn evidence(&self) -> Evidence {
        match self.kind {
            ItemKind::ReportedByOthers => Evidence::None,
            _ => self.evidence.unwrap_or_default(),
        }
    }
}

/// What the tax office applies after the value is copied; it only adds a note in the FinanzOnline view.
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum EstimateRule {
    #[serde(rename_all = "camelCase")]
    Cap {
        amount: Cents,
        #[serde(default)]
        carry_over: bool,
    },
    Requires {
        question: String,
        min: f64,
    },
    ReduceBy {
        question: String,
    },
    /// `perUnit` for each unit the integer question counts, at most `maxUnits` of them.
    #[serde(rename_all = "camelCase")]
    ReduceByPerUnit {
        question: String,
        per_unit: Cents,
        max_units: u32,
    },
}
