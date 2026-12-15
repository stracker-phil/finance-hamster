//! What a launch leaves for the page, held in Burrow's `LaunchQueue` until the page listens
//! (`useLaunchEvents` calls `launch_listen`); a page that loads again holds it once more.

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use ts_rs::TS;

use crate::events::LAUNCH_EVENT;
use crate::ipc::IpcMessage;
use crate::state::AppState;
use crate::window;

/// Something the page acts on once it listens: from the launch that started the app or a later one.
#[derive(Serialize, Debug, Clone, PartialEq, TS)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum LaunchEvent {
    Error {
        message: String,
    },
    Activate,
    /// A link's page and the header filter it carries (ADR 0087).
    Open {
        place: crate::links::Place,
        filter: String,
    },
}

impl LaunchEvent {
    /// What a launch message asks of the page; `None` for a hidden activation and the CLI's requests.
    pub fn from_message(message: IpcMessage) -> Option<Self> {
        match message {
            IpcMessage::Error { message } => Some(Self::Error { message }),
            IpcMessage::Activate { hidden: false } | IpcMessage::Show { .. } => {
                Some(Self::Activate)
            }
            IpcMessage::Open { place, filter } => Some(Self::Open { place, filter }),
            _ => None,
        }
    }
}

pub type LaunchQueue = burrow_core::launch::LaunchQueue<LaunchEvent>;

/// Hands the page what the message asks and shows the window, except for a hidden activation.
pub fn queue(handle: &AppHandle, message: IpcMessage) {
    let show = !matches!(message, IpcMessage::Activate { hidden: true });
    send(handle, message);
    if show {
        window::show_main(handle);
    }
}

/// Shows the owner `message` as an error in the window once the page listens.
pub fn tell(handle: &AppHandle, message: String) {
    send(handle, IpcMessage::Error { message });
}

/// Hands the page what the message asks without touching the window.
pub fn send(handle: &AppHandle, message: IpcMessage) {
    if let Some(event) = LaunchEvent::from_message(message) {
        launches(handle).send(event, |event| deliver(handle, event));
    }
}

/// The page listens: what was held reaches it in order.
#[tauri::command]
pub fn launch_listen(app: AppHandle) {
    launches(&app).listen(|event| deliver(&app, event));
}

/// The main window's page is loading again: launch events wait for its next `launch_listen`. Before the
/// state is managed nothing is listening yet.
pub fn hold(handle: &AppHandle) {
    if let Some(state) = handle.try_state::<AppState>() {
        state.inner().launches.hold();
    }
}

fn launches(handle: &AppHandle) -> &LaunchQueue {
    &handle.state::<AppState>().inner().launches
}

fn deliver(handle: &AppHandle, event: LaunchEvent) {
    if let Err(e) = handle.emit_to(window::MAIN, LAUNCH_EVENT, event) {
        log::warn!("Couldn't hand the page a launch event: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_error_message_becomes_an_error_event() {
        assert_eq!(
            LaunchEvent::from_message(IpcMessage::Error {
                message: "boom".into()
            }),
            Some(LaunchEvent::Error {
                message: "boom".into()
            })
        );
    }

    #[test]
    fn a_visible_activation_or_show_becomes_an_activate_event() {
        for message in [
            IpcMessage::Activate { hidden: false },
            IpcMessage::Show { focus: false },
            IpcMessage::Show { focus: true },
        ] {
            assert_eq!(
                LaunchEvent::from_message(message.clone()),
                Some(LaunchEvent::Activate),
                "{message:?}"
            );
        }
    }

    #[test]
    fn an_open_message_becomes_an_open_event_with_its_place_and_filter() {
        let place = crate::links::Place::Log { year: 2025 };
        assert_eq!(
            LaunchEvent::from_message(IpcMessage::Open {
                place: place.clone(),
                filter: "rent".into()
            }),
            Some(LaunchEvent::Open {
                place,
                filter: "rent".into()
            })
        );
    }

    #[test]
    fn an_unopened_url_message_leaves_no_event() {
        assert_eq!(
            LaunchEvent::from_message(IpcMessage::OpenUrl {
                url: "finance-hamster://p1/today".into()
            }),
            None
        );
    }

    #[test]
    fn a_hidden_activation_and_other_messages_leave_no_event() {
        for message in [
            IpcMessage::Activate { hidden: true },
            IpcMessage::Hide,
            IpcMessage::Quit,
            IpcMessage::Status,
        ] {
            assert_eq!(
                LaunchEvent::from_message(message.clone()),
                None,
                "{message:?}"
            );
        }
    }

    #[test]
    fn events_held_before_the_page_listens_arrive_once_in_order() {
        let queue = LaunchQueue::default();
        let mut delivered = Vec::new();
        for message in [
            IpcMessage::Error {
                message: "first".into(),
            },
            IpcMessage::Activate { hidden: false },
            IpcMessage::Error {
                message: "second".into(),
            },
        ] {
            let event = LaunchEvent::from_message(message).unwrap();
            queue.send(event, |event| delivered.push(event));
        }
        assert_eq!(delivered, vec![]);

        queue.listen(|event| delivered.push(event));
        queue.listen(|event| delivered.push(event));

        assert_eq!(
            delivered,
            vec![
                LaunchEvent::Error {
                    message: "first".into()
                },
                LaunchEvent::Activate,
                LaunchEvent::Error {
                    message: "second".into()
                },
            ]
        );
    }

    #[test]
    fn events_have_their_wire_shape() {
        assert_eq!(
            serde_json::to_value(LaunchEvent::Error {
                message: "boom".into()
            })
            .unwrap(),
            serde_json::json!({ "type": "error", "message": "boom" })
        );
        assert_eq!(
            serde_json::to_value(LaunchEvent::Activate).unwrap(),
            serde_json::json!({ "type": "activate" })
        );
        assert_eq!(
            serde_json::to_value(LaunchEvent::Open {
                place: crate::links::Place::Archive { year: 2024 },
                filter: "rent".into()
            })
            .unwrap(),
            serde_json::json!({
                "type": "open",
                "place": { "page": "archive", "year": 2024 },
                "filter": "rent"
            })
        );
    }
}
