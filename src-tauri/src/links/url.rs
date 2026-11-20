//! Links as URLs (ADR 0087): `<scheme>://<profile>/<page>/<id>?<view and filters>`, such as
//! `finance-hamster://alex/account/acc-1?q=amazon&open=1` or `finance-hamster://alex/year/2025?view=finanzonline`.

use std::collections::HashMap;

use url::Url;

use super::place::{Link, Place, YearView};
use crate::error::{AppError, AppResult};
use crate::statements::line_filter::LineFilter;

/// The account page's segment for every account's lines.
const ALL_ACCOUNTS: &str = "all";

fn invalid() -> AppError {
    AppError::InvalidInput(crate::tr!(
        "This isn't a Hamster link",
        "Das ist kein Hamster-Link"
    ))
}

/// A serde word such as `finanzonline` or `missing_invoice`.
fn word<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

fn from_word<T: serde::de::DeserializeOwned>(text: &str) -> Option<T> {
    serde_json::from_value(serde_json::Value::String(text.to_string())).ok()
}

pub fn to_url(scheme: &str, link: &Link) -> String {
    let mut segments: Vec<String> = Vec::new();
    let mut query: Vec<(&str, String)> = Vec::new();
    let mut push = |s: &str| segments.push(s.to_string());
    match &link.place {
        Place::Today => push("today"),
        Place::Subscriptions { subscription_id } => {
            push("subscriptions");
            if let Some(id) = subscription_id {
                push(id);
            }
        }
        Place::Statements { year } => {
            push("statements");
            if let Some(year) = year {
                query.push(("year", year.to_string()));
            }
        }
        Place::Documents { tab } => {
            push("documents");
            if let Some(tab) = tab {
                push(&word(tab));
            }
        }
        Place::Statement { statement_id } => {
            push("statement");
            push(statement_id);
        }
        Place::Other { other_id } => {
            push("other");
            push(other_id);
        }
        Place::Payslip { payslip_id } => {
            push("payslip");
            push(payslip_id);
        }
        Place::Review {
            line_id,
            account_id,
        } => {
            push("review");
            if let Some(line) = line_id {
                query.push(("line", line.clone()));
            }
            if let Some(account) = account_id {
                query.push(("account", account.clone()));
            }
        }
        Place::Account {
            account_id,
            statement_id,
            line_filter,
        } => {
            push("account");
            push(account_id.as_deref().unwrap_or(ALL_ACCOUNTS));
            if let Some(statement) = statement_id {
                query.push(("statement", statement.clone()));
            }
            if let Some(filter) = line_filter {
                if filter.open {
                    query.push(("open", "1".into()));
                }
                if !filter.conditions.is_empty() {
                    let conditions = serde_json::to_string(&filter.conditions).unwrap_or_default();
                    query.push(("where", conditions));
                }
            }
        }
        Place::Year {
            year,
            attention,
            view,
        } => {
            push("year");
            push(&year.to_string());
            if let Some(view) = view {
                query.push(("view", word(view)));
            }
            if let Some(attention) = attention {
                query.push(("attention", word(attention)));
            }
        }
        Place::Document { document_id, year } => {
            push("document");
            push(document_id);
            if let Some(year) = year {
                query.push(("year", year.to_string()));
            }
        }
        Place::Log { year } => {
            push("log");
            push(&year.to_string());
        }
        Place::Archive { year } => {
            push("archive");
            push(&year.to_string());
        }
    }
    if !link.filter.is_empty() {
        query.push(("q", link.filter.clone()));
    }
    let mut url = Url::parse(&format!("{scheme}://{}/", link.profile))
        .unwrap_or_else(|_| Url::parse(&format!("{scheme}://profile/")).expect("a valid base"));
    if let Ok(mut path) = url.path_segments_mut() {
        path.clear().extend(&segments);
    }
    if !query.is_empty() {
        url.query_pairs_mut().extend_pairs(query);
    }
    url.to_string()
}

pub fn parse(scheme: &str, text: &str) -> AppResult<Link> {
    let url = Url::parse(text.trim()).map_err(|_| invalid())?;
    if url.scheme() != scheme {
        return Err(invalid());
    }
    let profile = url
        .host_str()
        .filter(|h| !h.is_empty())
        .ok_or_else(invalid)?
        .to_string();
    let segments: Vec<String> = url
        .path_segments()
        .map(|s| s.filter(|p| !p.is_empty()).map(str::to_string).collect())
        .unwrap_or_default();
    let query: HashMap<String, String> = url.query_pairs().into_owned().collect();
    let get = |key: &str| query.get(key).cloned();
    let number = |text: &str| text.parse::<i32>().map_err(|_| invalid());
    let id = |i: usize| segments.get(i).cloned().ok_or_else(invalid);
    let page = segments.first().map(String::as_str).unwrap_or("today");
    let place = match page {
        "today" => Place::Today,
        "subscriptions" => Place::Subscriptions {
            subscription_id: segments.get(1).cloned(),
        },
        "statements" => Place::Statements {
            year: get("year").map(|y| number(&y)).transpose()?,
        },
        "documents" => Place::Documents {
            tab: segments.get(1).and_then(|t| from_word(t)),
        },
        "statement" => Place::Statement {
            statement_id: id(1)?,
        },
        "other" => Place::Other { other_id: id(1)? },
        "payslip" => Place::Payslip { payslip_id: id(1)? },
        "review" => Place::Review {
            line_id: get("line"),
            account_id: get("account"),
        },
        "account" => {
            let account = id(1)?;
            let conditions = match get("where") {
                Some(json) => serde_json::from_str(&json).map_err(|_| invalid())?,
                None => Vec::new(),
            };
            let open = get("open").is_some_and(|v| v == "1");
            Place::Account {
                account_id: (account != ALL_ACCOUNTS).then_some(account),
                statement_id: get("statement"),
                line_filter: (open || !conditions.is_empty())
                    .then_some(LineFilter { open, conditions }),
            }
        }
        "year" => Place::Year {
            year: number(&id(1)?)?,
            view: get("view").and_then(|v| from_word::<YearView>(&v)),
            attention: get("attention").and_then(|a| from_word(&a)),
        },
        "document" => Place::Document {
            document_id: id(1)?,
            year: get("year").map(|y| number(&y)).transpose()?,
        },
        "log" => Place::Log {
            year: number(&id(1)?)?,
        },
        "archive" => Place::Archive {
            year: number(&id(1)?)?,
        },
        _ => return Err(invalid()),
    };
    Ok(Link {
        profile,
        place,
        filter: get("q").unwrap_or_default(),
    })
}
