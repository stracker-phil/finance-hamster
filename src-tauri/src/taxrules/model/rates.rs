//! The year's rates: Kilometergeld per vehicle and the income tax tariff.

use serde::{Deserialize, Serialize};

use super::{Cents, SourceRef, default_true};

#[derive(Deserialize, Serialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Rates {
    #[serde(default)]
    pub kilometergeld: Vec<KmRate>,
    /// Only for the rough refund estimate (ADR 0065); never changes a copy value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub income_tax: Option<IncomeTax>,
}

/// The year's income tax tariff (EStG § 33).
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IncomeTax {
    /// Ascending; the last one has no `upTo`.
    pub brackets: Vec<TaxBracket>,
    /// Subtracted from the tariff tax, which never goes below 0.
    pub verkehrsabsetzbetrag: Cents,
    #[serde(default = "default_true")]
    pub verified: bool,
    #[serde(default)]
    pub source: Option<SourceRef>,
}

#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TaxBracket {
    /// The income up to which `percent` applies; None for the top bracket.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub up_to: Option<Cents>,
    pub percent: u32,
}

#[derive(Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub enum Vehicle {
    Car,
    Motorbike,
    Bicycle,
}

impl Vehicle {
    pub fn as_str(self) -> &'static str {
        match self {
            Vehicle::Car => "car",
            Vehicle::Motorbike => "motorbike",
            Vehicle::Bicycle => "bicycle",
        }
    }
}

#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct KmRate {
    pub vehicle: Vehicle,
    pub per_km: Cents,
    pub from: String,
    pub to: String,
    #[serde(default = "default_true")]
    pub verified: bool,
    #[serde(default)]
    pub source: Option<SourceRef>,
}
