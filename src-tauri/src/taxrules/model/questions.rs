//! The questions a rules file asks and how the year check asks them, with their German texts.

use serde::{Deserialize, Serialize};

use super::{shown, shown_opt};

#[derive(Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum QuestionType {
    Integer,
    Amount,
}

#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Question {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub help: Option<String>,
    #[serde(rename = "type")]
    pub kind: QuestionType,
    #[serde(default)]
    pub unit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ask: Option<Ask>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub de: Option<QuestionDe>,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct QuestionDe {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
}

impl Question {
    pub fn display_label(&self) -> &str {
        shown(&self.label, self.de.as_ref().and_then(|d| d.label.as_ref()))
    }

    pub fn display_help(&self) -> Option<&str> {
        shown_opt(
            self.help.as_ref(),
            self.de.as_ref().and_then(|d| d.help.as_ref()),
        )
    }

    pub fn display_unit(&self) -> Option<&str> {
        shown_opt(
            self.unit.as_ref(),
            self.de.as_ref().and_then(|d| d.unit.as_ref()),
        )
    }
}

/// How the year check asks about an item or question.
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Ask {
    /// Lower comes first; equal orders keep the file's order.
    pub order: u32,
    pub question: String,
    #[serde(default)]
    pub hint: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub de: Option<AskDe>,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct AskDe {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub question: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
}

impl Ask {
    pub fn display_question(&self) -> &str {
        shown(
            &self.question,
            self.de.as_ref().and_then(|d| d.question.as_ref()),
        )
    }

    pub fn display_hint(&self) -> Option<&str> {
        shown_opt(
            self.hint.as_ref(),
            self.de.as_ref().and_then(|d| d.hint.as_ref()),
        )
    }
}
