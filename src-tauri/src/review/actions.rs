//! The answers to "What is this line?": their names, what each needs picked and whether "Always" makes a rule
//! with it; the checks a hand decision passes.

use serde::Serialize;
use ts_rs::TS;

use crate::db::Db;
use crate::error::{AppError, AppResult};
use crate::rules::{self, store::Action};
use crate::subscriptions;
use crate::tr;

/// One answer to "What is this line?", as Review and the Account page's Change sheet offer it.
#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct ActionOption {
    pub action: Action,
    pub label: String,
    pub hint: String,
    /// "Always" adds a rule with it (`makes_rule`).
    pub makes_rule: bool,
    /// What deciding says while its pick is missing: the item of ANV, the subscription of a charge.
    pub missing: Option<String>,
}

/// A subscription finds its charges by its own bank text, so a Subscription decision makes no rule.
pub fn makes_rule(action: Action) -> bool {
    action != Action::Subscription
}

fn missing_item() -> String {
    tr!(
        "Choose the item it counts as",
        "Wähle den Posten, für den sie zählt"
    )
}

fn missing_subscription() -> String {
    tr!(
        "Choose the subscription it belongs to",
        "Wähle das Abo, zu dem sie gehört"
    )
}

/// The action's name, as the choices and the labels of decisions say it.
pub(super) fn label(action: Action) -> String {
    match action {
        Action::Anv => "ANV".into(),
        Action::Subscription => tr!("Subscription", "Abo"),
        Action::Ignore => tr!("Ignore", "Ignorieren"),
    }
}

pub fn action_options() -> Vec<ActionOption> {
    [Action::Anv, Action::Subscription, Action::Ignore]
        .into_iter()
        .map(|action| {
            let (hint, missing) = match action {
                Action::Anv => (
                    tr!("Counts for the tax year", "Zählt fürs Steuerjahr"),
                    Some(missing_item()),
                ),
                Action::Subscription => (
                    tr!("Recurring payment", "Wiederkehrende Zahlung"),
                    Some(missing_subscription()),
                ),
                Action::Ignore => (tr!("Not relevant", "Nicht relevant"), None),
            };
            ActionOption {
                action,
                label: label(action),
                hint,
                makes_rule: makes_rule(action),
                missing,
            }
        })
        .collect()
}

/// The subscription a Subscription decision links, which must exist; other actions link none.
pub(super) fn checked_subscription(
    db: &Db,
    action: Action,
    subscription_id: Option<String>,
) -> AppResult<Option<String>> {
    if action != Action::Subscription {
        return Ok(None);
    }
    let id = subscription_id.unwrap_or_default();
    if !db
        .read(subscriptions::store::subscriptions)?
        .iter()
        .any(|s| s.id == id)
    {
        return Err(AppError::InvalidField {
            field: "review.subscription".into(),
            message: missing_subscription(),
        });
    }
    Ok(Some(id))
}

/// The item an ANV decision assigns, which must be one of the year's; other actions assign none.
pub(super) fn checked_item_key(
    db: &Db,
    action: Action,
    item_key: Option<String>,
) -> AppResult<Option<String>> {
    if action != Action::Anv {
        return Ok(None);
    }
    let key = item_key.unwrap_or_default();
    if !rules::items(db)?.iter().any(|i| i.key == key) {
        return Err(AppError::InvalidField {
            field: "review.item".into(),
            message: missing_item(),
        });
    }
    Ok(Some(key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_options_come_in_the_order_anv_subscription_ignore() {
        let actions: Vec<Action> = action_options().into_iter().map(|o| o.action).collect();

        assert_eq!(actions, [Action::Anv, Action::Subscription, Action::Ignore]);
    }

    #[test]
    fn only_a_subscription_decision_makes_no_rule() {
        for (action, expected) in [
            (Action::Anv, true),
            (Action::Subscription, false),
            (Action::Ignore, true),
        ] {
            assert_eq!(makes_rule(action), expected, "{action:?}");
        }
    }

    #[test]
    fn each_option_carries_what_its_pick_is_missing() {
        let missing: Vec<(Action, Option<String>)> = action_options()
            .into_iter()
            .map(|o| (o.action, o.missing))
            .collect();

        assert_eq!(
            missing,
            [
                (
                    Action::Anv,
                    Some("Choose the item it counts as".to_string())
                ),
                (
                    Action::Subscription,
                    Some("Choose the subscription it belongs to".to_string())
                ),
                (Action::Ignore, None),
            ]
        );
    }

    #[test]
    fn the_option_makes_rule_flag_follows_the_action() {
        for option in action_options() {
            assert_eq!(
                option.makes_rule,
                makes_rule(option.action),
                "{:?}",
                option.action
            );
        }
    }
}
