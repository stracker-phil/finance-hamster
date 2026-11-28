//! Every page a link can open, as the window's routes name them, with the view and filters that belong to it.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::search::DocumentsTab;
use crate::statements::line_filter::LineFilter;
use crate::year::page::AttentionKind;

/// The lists a tax year page shows its entries in.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub enum YearView {
    Categories,
    Months,
    Finanzonline,
    Notes,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, TS)]
#[serde(
    tag = "page",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub enum Place {
    Today,
    Subscriptions {
        subscription_id: Option<String>,
    },
    Statements {
        year: Option<i32>,
    },
    Documents {
        tab: Option<DocumentsTab>,
    },
    Statement {
        statement_id: String,
    },
    Other {
        other_id: String,
    },
    Review {
        line_id: Option<String>,
        account_id: Option<String>,
    },
    /// No account: every account's lines.
    Account {
        account_id: Option<String>,
        statement_id: Option<String>,
        line_filter: Option<LineFilter>,
    },
    Year {
        year: i32,
        attention: Option<AttentionKind>,
        view: Option<YearView>,
    },
    Document {
        document_id: String,
        year: Option<i32>,
    },
    Payslip {
        payslip_id: String,
    },
    Log {
        year: i32,
    },
    Archive {
        year: i32,
    },
}

/// A place in one profile, with the header's filter text.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct Link {
    pub profile: String,
    pub place: Place,
    /// Empty without a filter.
    pub filter: String,
}
