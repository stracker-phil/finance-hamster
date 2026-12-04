//! What the Account page shows: an account's lines, or every account's, grouped by statement, each with how it was
//! decided, narrowed by the header's text and the page's filter (ADR 0070).

use std::collections::BTreeSet;

use chrono::NaiveDate;
use serde::Serialize;
use ts_rs::TS;

use super::line_filter::{LineFacts, LineFilter, texts};
use super::store::{self, StatementRow, TransactionRow};
use crate::accounts;
use crate::date::{self, DateOrder};
use crate::db::Db;
use crate::documents::payments::{self, LinkedDocument};
use crate::error::{AppError, AppResult};
use crate::money::{Money, format_money, format_signed};
use crate::rules::store::{self as rules_store, Action, DecisionRow};
use crate::rules::{self, ItemOption};
use crate::settings::NumberFormat;
use crate::subscriptions::store::{self as subscriptions_store, SubscriptionRow};
use crate::{tr, tr_plural};

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct LineView {
    pub id: String,
    /// `10 Nov`.
    pub date: String,
    /// The merchant, the counterparty or the booking text.
    pub title: String,
    /// The foreign amount of a card payment, `USD 24.00`.
    pub original: Option<String>,
    /// `−€22.48`, `+€2,850.00`.
    pub amount: String,
    pub credit: bool,
    pub transfer: bool,
    pub status: LineStatus,
    /// `Books & magazines`, `Ignored by rule`, `Waiting for review`.
    pub note: Option<String>,
    /// What the line was decided as, for changing it: the action (Ignore while undecided), the item of an ANV
    /// line, the subscription of a charge.
    pub action: Action,
    pub item_key: Option<String>,
    pub subscription_id: Option<String>,
    /// The documents linked to the line as their payment.
    pub documents: Vec<LinkedDocument>,
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub enum LineStatus {
    Review,
    Anv,
    Subscription,
    Ignored,
    Transfer,
}

fn status(
    t: &TransactionRow,
    decision: Option<&DecisionRow>,
    items: &[ItemOption],
) -> (LineStatus, Option<String>) {
    let Some(d) = decision else {
        return (
            LineStatus::Review,
            Some(tr!("Waiting for review", "Wartet auf Prüfung")),
        );
    };
    match d.kind {
        Action::Anv => {
            let label = d
                .item_key
                .as_ref()
                .and_then(|key| items.iter().find(|i| &i.key == key))
                .map(|i| i.label.clone());
            (LineStatus::Anv, label)
        }
        Action::Subscription => (LineStatus::Subscription, None),
        Action::Ignore
            if t.transfer || d.rule_id.as_deref() == Some(crate::rules::TRANSFERS_ID) =>
        {
            (LineStatus::Transfer, None)
        }
        Action::Ignore => {
            let text = if d.by_hand() {
                tr!("Ignored", "Ignoriert")
            } else {
                tr!("Ignored by rule", "Per Regel ignoriert")
            };
            (LineStatus::Ignored, Some(text))
        }
    }
}

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct StatementGroup {
    pub id: String,
    /// `Nr. 003/2026`, `Private · Nr. 003/2026` among all accounts.
    pub label: String,
    /// `7 Sep – 10 Nov`.
    pub range: String,
    /// `62 lines`.
    pub count: String,
    pub lines: Vec<LineView>,
    /// The statements missing between this one and the next older one, in words.
    pub missing_before: Option<String>,
}

/// `Nr. 002/2026 was never imported` when `older` isn't the statement just before `newer`.
fn missing_between(older: &StatementRow, newer: &StatementRow) -> Option<String> {
    if super::view::follows(older, newer) {
        return None;
    }
    Some(
        if newer.year == older.year && newer.number == older.number + 2 {
            tr!(
                "Nr. {:03}/{} was never imported",
                "Nr. {:03}/{} wurde nie importiert",
                older.number + 1,
                older.year
            )
        } else {
            tr!(
                "Statements between Nr. {:03}/{} and Nr. {:03}/{} were never imported",
                "Kontoauszüge zwischen Nr. {:03}/{} und Nr. {:03}/{} wurden nie importiert",
                older.number,
                older.year,
                newer.number,
                newer.year
            )
        },
    )
}

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct AccountLines {
    /// None for all accounts.
    pub id: Option<String>,
    pub name: String,
    /// Empty for all accounts.
    pub iban_masked: String,
    pub groups: Vec<StatementGroup>,
    /// The months with lines, newest first, for the filter's "in month".
    pub months: Vec<FilterChoice>,
    /// The ANV items and the subscriptions, for the filter's conditions on them.
    pub items: Vec<FilterChoice>,
    pub subscriptions: Vec<FilterChoice>,
    /// The listed lines summed while anything narrows them (ADR 0071); None otherwise.
    pub summary: Option<LinesSummary>,
}

/// `12 lines`, `+€34,200.00` in, `−€410.00` out, and the net; a direction without lines is None.
#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct LinesSummary {
    pub count: String,
    pub credits: Option<String>,
    pub debits: Option<String>,
    pub total: String,
}

fn summary(cents: &[i64], format: NumberFormat) -> LinesSummary {
    let n = cents.len();
    let sum = |keep: fn(&i64) -> bool| {
        let picked: Vec<i64> = cents.iter().copied().filter(keep).collect();
        (!picked.is_empty()).then(|| format_signed(&Money::eur(picked.iter().sum()), format))
    };
    LinesSummary {
        count: tr_plural!(n, "{n} line", "{n} lines", "{n} Buchung", "{n} Buchungen"),
        credits: sum(|c| *c > 0),
        debits: sum(|c| *c < 0),
        total: format_signed(&Money::eur(cents.iter().sum()), format),
    }
}

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct FilterChoice {
    /// `2026-01`, an item key, a subscription id.
    pub value: String,
    /// `January 2026`, `Books & magazines`, `Streamflix`.
    pub label: String,
}

fn item_choices(items: &[ItemOption]) -> Vec<FilterChoice> {
    items
        .iter()
        .map(|i| FilterChoice {
            value: i.key.clone(),
            label: i.label.clone(),
        })
        .collect()
}

fn subscription_choices(subscriptions: &[SubscriptionRow]) -> Vec<FilterChoice> {
    subscriptions
        .iter()
        .map(|s| FilterChoice {
            value: s.id.clone(),
            label: s.name.clone(),
        })
        .collect()
}

/// By value date, newest first; a day's lines in reverse bank order, so the latest booking leads.
fn newest_first(lines: &mut [TransactionRow]) {
    lines.sort_by(|a, b| (&b.value_date, b.page, b.row).cmp(&(&a.value_date, a.page, a.row)));
}

/// `10 Nov` from a stored `YYYY-MM-DD`; empty when unreadable.
fn day_month_or_empty(iso: &str, order: DateOrder) -> String {
    date::parse(iso)
        .map(|d| date::day_month(d, order))
        .unwrap_or_default()
}

fn line_view(
    t: TransactionRow,
    decision: Option<&DecisionRow>,
    documents: Vec<LinkedDocument>,
    items: &[ItemOption],
    format: NumberFormat,
    order: DateOrder,
) -> LineView {
    let (line_status, note) = status(&t, decision, items);
    let title = t.merchant.or(t.counterparty).unwrap_or(t.text);
    let original = match (t.original_cents, t.original_currency) {
        (Some(cents), Some(currency)) => Some(format_money(&Money { cents, currency }, format)),
        _ => None,
    };
    LineView {
        date: day_month_or_empty(&t.value_date, order),
        title,
        original,
        amount: format_signed(&Money::eur(t.cents), format),
        credit: t.cents > 0,
        transfer: t.transfer,
        status: line_status,
        note,
        action: decision.map_or(Action::Ignore, |d| d.kind),
        item_key: decision.and_then(|d| d.item_key.clone()),
        subscription_id: decision.and_then(|d| d.subscription_id.clone()),
        documents,
        id: t.id,
    }
}

/// The account's lines grouped by statement, newest first; every account's when `account_id` is None, their
/// statements interleaved by end date. Lines before the first tax year are left out, and so is a statement
/// without a line left after `query` and `filter`.
pub fn account_lines(
    db: &Db,
    account_id: Option<&str>,
    query: &str,
    filter: &LineFilter,
    format: NumberFormat,
    order: DateOrder,
    today: NaiveDate,
) -> AppResult<AccountLines> {
    let every = db.read(accounts::rows)?;
    let shown = match account_id {
        Some(id) => vec![
            every
                .into_iter()
                .find(|a| a.id == id)
                .ok_or_else(|| AppError::NotFound(tr!("No account {id}", "Kein Konto {id}")))?,
        ],
        None => every,
    };
    let decisions = db.read(rules_store::decisions)?;
    let items = rules::items(db)?;
    let subscriptions = db.read(subscriptions_store::subscriptions)?;
    let paid_by = payments::by_line(db)?;
    let paying = db.read(crate::documents::links::paying_lines)?;
    let facts = |t: &TransactionRow| {
        let decision = decisions.get(&t.id);
        let subscription_id = decision.and_then(|d| d.subscription_id.as_deref());
        let subscription_item = subscription_id
            .and_then(|id| subscriptions.iter().find(|s| s.id == id))
            .and_then(|s| s.item_key.as_deref());
        LineFacts {
            status: status(t, decision, &items).0,
            item_key: decision
                .filter(|d| d.kind == Action::Anv)
                .and_then(|d| d.item_key.as_deref())
                .or(subscription_item),
            subscription_id,
            has_receipt: paying.contains(&t.id),
        }
    };
    let tracked = db.read(crate::taxyears::TrackedFrom::load)?;
    let text = crate::filter::Filter::new(query);
    let narrowed = !text.is_empty() || filter.narrows();
    let mut months = BTreeSet::new();
    let mut listed: Vec<i64> = Vec::new();
    let mut groups: Vec<(String, StatementGroup)> = Vec::new();
    for account in &shown {
        // Newest first.
        let statements = db.read(|c| store::statements_of(c, &account.id))?;
        let olders: Vec<Option<StatementRow>> = statements
            .iter()
            .skip(1)
            .cloned()
            .map(Some)
            .chain([None])
            .collect();
        for (s, older) in statements.into_iter().zip(olders) {
            let missing_before = older.as_ref().and_then(|o| missing_between(o, &s));
            if !tracked.keeps(&s.to_date) {
                continue;
            }
            let all: Vec<TransactionRow> = db
                .read(|c| store::transactions_of(c, &s.id))?
                .into_iter()
                .filter(|t| tracked.keeps(&t.value_date))
                .collect();
            months.extend(
                all.iter()
                    .filter_map(|t| t.value_date.get(..7).map(str::to_string)),
            );
            let mut lines: Vec<TransactionRow> = all
                .into_iter()
                .filter(|t| text.keeps(texts(t)) && filter.keeps(t, &facts(t), today))
                .collect();
            newest_first(&mut lines);
            if lines.is_empty() && narrowed {
                continue;
            }
            listed.extend(lines.iter().map(|t| t.cents));
            let number = format!("Nr. {:03}/{}", s.number, s.year);
            let range = format!(
                "{} – {}",
                day_month_or_empty(&s.from_date, order),
                day_month_or_empty(&s.to_date, order)
            );
            let group = StatementGroup {
                label: match account_id {
                    Some(_) => number,
                    None => format!("{} · {number}", account.name),
                },
                range,
                count: {
                    let n = lines.len();
                    tr_plural!(n, "{n} line", "{n} lines", "{n} Buchung", "{n} Buchungen")
                },
                lines: lines
                    .into_iter()
                    .map(|t| {
                        let decision = decisions.get(&t.id);
                        let documents = paid_by.get(&t.id).cloned().unwrap_or_default();
                        line_view(t, decision, documents, &items, format, order)
                    })
                    .collect(),
                missing_before,
                id: s.id,
            };
            groups.push((s.to_date, group));
        }
    }
    groups.sort_by(|a, b| b.0.cmp(&a.0));
    let months = months
        .into_iter()
        .rev()
        .filter_map(|value| {
            let first = date::parse(&format!("{value}-01"))?;
            Some(FilterChoice {
                label: date::month_year(first),
                value,
            })
        })
        .collect();
    let groups = groups.into_iter().map(|(_, g)| g).collect();
    let summary = narrowed.then(|| summary(&listed, format));
    Ok(match (account_id, shown.first()) {
        (Some(_), Some(account)) => AccountLines {
            iban_masked: accounts::mask_iban(&account.iban),
            id: Some(account.id.clone()),
            name: account.name.clone(),
            groups,
            months,
            items: item_choices(&items),
            subscriptions: subscription_choices(&subscriptions),
            summary,
        },
        _ => AccountLines {
            id: None,
            name: tr!("All transactions", "Alle Buchungen"),
            iban_masked: String::new(),
            groups,
            months,
            items: item_choices(&items),
            subscriptions: subscription_choices(&subscriptions),
            summary,
        },
    })
}
