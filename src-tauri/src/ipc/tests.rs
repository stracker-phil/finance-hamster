use std::path::Path;

use burrow_core::ipc::{Forward, Handler, bind, request, try_forward};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::mpsc;

use super::*;
use crate::error::{AppError, ErrorKind};
use crate::test_support::temp_config_dir;

/// Hands every message to a channel; `Error` fails with its text, anything else answers its kind.
struct Channel(mpsc::UnboundedSender<IpcMessage>);

impl Handler for Channel {
    type Message = IpcMessage;
    type Result = serde_json::Value;
    type Error = IpcError;

    fn kind(message: &IpcMessage) -> &'static str {
        message.kind()
    }

    async fn handle(&self, message: IpcMessage) -> HandlerResult {
        let _ = self.0.send(message.clone());
        match message {
            IpcMessage::Error { message } => Err(IpcError::new(
                ErrorKind::InvalidInput,
                format!("failed: {message}"),
            )),
            other => Ok(serde_json::json!({ "handled": other.kind() })),
        }
    }

    fn malformed(&self) -> IpcError {
        IpcError::unknown_message()
    }
}

fn serve_into_channel(socket: &Path) -> mpsc::UnboundedReceiver<IpcMessage> {
    let (tx, rx) = mpsc::unbounded_channel();
    let lock = crate::instance::lock(socket.parent().unwrap())
        .unwrap()
        .unwrap();
    let listener = bind(socket, &lock).unwrap();
    tokio::spawn(async move {
        let _lock = lock;
        burrow_core::ipc::serve(listener, Channel(tx), TIMEOUT).await;
    });
    rx
}

async fn ask(socket: &Path, message: IpcMessage) -> HandlerResult {
    let socket = socket.to_path_buf();
    tokio::task::spawn_blocking(move || request(&socket, &message, TIMEOUT))
        .await
        .unwrap()
        .unwrap()
        .unwrap()
}

async fn forward(socket: &Path, message: IpcMessage) -> Forward {
    let socket = socket.to_path_buf();
    tokio::task::spawn_blocking(move || try_forward(&socket, &message, TIMEOUT))
        .await
        .unwrap()
        .unwrap()
}

/// Sends raw bytes and returns whatever the server answers before closing.
async fn raw_exchange(socket: &Path, bytes: &[u8]) -> String {
    let mut stream = tokio::net::UnixStream::connect(socket).await.unwrap();
    let _ = stream.write_all(bytes).await;
    let mut reply = String::new();
    let _ = stream.read_to_string(&mut reply).await;
    reply
}

fn activate() -> IpcMessage {
    IpcMessage::Activate { hidden: false }
}

#[tokio::test]
async fn successful_request_is_answered_with_the_handler_result() {
    let dir = temp_config_dir();
    let socket = dir.path().join("hamster.sock");
    let mut rx = serve_into_channel(&socket);

    let result = ask(&socket, activate()).await;

    assert_eq!(result, Ok(serde_json::json!({ "handled": "Activate" })));
    assert_eq!(rx.recv().await.unwrap(), activate());
}

#[tokio::test]
async fn failing_request_is_answered_with_the_handler_error() {
    let dir = temp_config_dir();
    let socket = dir.path().join("hamster.sock");
    let _rx = serve_into_channel(&socket);

    let result = ask(
        &socket,
        IpcMessage::Error {
            message: "x".into(),
        },
    )
    .await;

    assert_eq!(
        result,
        Err(IpcError::new(ErrorKind::InvalidInput, "failed: x"))
    );
}

#[tokio::test]
async fn replies_carry_the_error_kind_and_message_on_the_wire() {
    let dir = temp_config_dir();
    let socket = dir.path().join("hamster.sock");
    let _rx = serve_into_channel(&socket);

    let reply = raw_exchange(
        &socket,
        b"{\"id\":\"7\",\"message\":{\"type\":\"error\",\"message\":\"x\"}}\n",
    )
    .await;

    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&reply).unwrap(),
        serde_json::json!({
            "id": "7",
            "ok": false,
            "result": null,
            "error": { "kind": "invalid_input", "message": "failed: x" }
        })
    );
}

#[test]
fn messages_have_their_wire_shape() {
    #[allow(unused_mut)]
    let mut cases = vec![
        (
            IpcMessage::Activate { hidden: true },
            serde_json::json!({ "type": "activate", "hidden": true }),
        ),
        (
            IpcMessage::Error {
                message: "boom".into(),
            },
            serde_json::json!({ "type": "error", "message": "boom" }),
        ),
        (
            IpcMessage::Show { focus: true },
            serde_json::json!({ "type": "show", "focus": true }),
        ),
        (IpcMessage::Hide, serde_json::json!({ "type": "hide" })),
        (IpcMessage::Quit, serde_json::json!({ "type": "quit" })),
        (IpcMessage::Status, serde_json::json!({ "type": "status" })),
        (
            IpcMessage::Run {
                id: "go:today".into(),
            },
            serde_json::json!({ "type": "run", "id": "go:today" }),
        ),
    ];
    #[cfg(debug_assertions)]
    cases.push((
        IpcMessage::Eval { js: "1 + 1".into() },
        serde_json::json!({ "type": "eval", "js": "1 + 1" }),
    ));
    for (message, wire) in cases {
        assert_eq!(serde_json::to_value(&message).unwrap(), wire, "{wire}");
        assert_eq!(
            serde_json::from_value::<IpcMessage>(wire.clone()).unwrap(),
            message,
            "{wire}"
        );
    }
}

#[test]
fn ipc_error_from_an_app_error_keeps_its_kind_and_display_text() {
    let cases = [
        (
            AppError::InvalidField {
                field: "title".into(),
                message: "must not be empty".into(),
            },
            IpcError::new(ErrorKind::InvalidInput, "`title`: must not be empty"),
        ),
        (
            AppError::Io("denied".into()),
            IpcError::new(ErrorKind::Io, "File error: denied"),
        ),
        (
            AppError::NotFound("No such statement".into()),
            IpcError::new(ErrorKind::NotFound, "No such statement"),
        ),
    ];
    for (error, expected) in cases {
        assert_eq!(IpcError::from(error.clone()), expected, "{error:?}");
    }
}

#[tokio::test]
async fn malformed_line_is_answered_with_an_error_and_reaches_no_handler() {
    let dir = temp_config_dir();
    let socket = dir.path().join("hamster.sock");
    let mut rx = serve_into_channel(&socket);

    let reply = raw_exchange(&socket, b"{\"type\": nope\n").await;
    let reply: serde_json::Value = serde_json::from_str(&reply).unwrap();
    assert_eq!(reply["ok"], false);
    assert_eq!(
        serde_json::from_value::<IpcError>(reply["error"].clone()).unwrap(),
        IpcError::unknown_message()
    );

    assert_eq!(forward(&socket, activate()).await, Forward::Delivered);
    assert_eq!(rx.recv().await.unwrap(), activate());
}

#[test]
fn message_kinds_name_the_variant_without_its_payload() {
    for (message, kind) in [
        (IpcMessage::Status, "Status"),
        (
            IpcMessage::Run {
                id: "go:today".into(),
            },
            "Run",
        ),
        (IpcMessage::Link { markdown: true }, "Link"),
        (
            IpcMessage::OpenUrl {
                url: "finance-hamster://p1/today".into(),
            },
            "OpenUrl",
        ),
        (
            IpcMessage::Open {
                place: crate::links::Place::Today,
                filter: String::new(),
            },
            "Open",
        ),
    ] {
        assert_eq!(message.kind(), kind);
    }
}

#[test]
fn link_messages_have_their_wire_shape() {
    for (message, wire) in [
        (
            IpcMessage::Link { markdown: true },
            serde_json::json!({ "type": "link", "markdown": true }),
        ),
        (
            IpcMessage::OpenUrl {
                url: "finance-hamster://p1/today".into(),
            },
            serde_json::json!({ "type": "openUrl", "url": "finance-hamster://p1/today" }),
        ),
        (
            IpcMessage::Open {
                place: crate::links::Place::Statements { year: Some(2024) },
                filter: "rent".into(),
            },
            serde_json::json!({
                "type": "open",
                "place": { "page": "statements", "year": 2024 },
                "filter": "rent"
            }),
        ),
    ] {
        assert_eq!(serde_json::to_value(&message).unwrap(), wire);
        assert_eq!(serde_json::from_value::<IpcMessage>(wire).unwrap(), message);
    }
}

#[test]
fn link_without_markdown_deserializes_as_plain() {
    let message: IpcMessage = serde_json::from_str(r#"{"type":"link"}"#).unwrap();
    assert_eq!(message, IpcMessage::Link { markdown: false });
}

#[test]
fn activate_without_hidden_deserializes_as_not_hidden() {
    let message: IpcMessage = serde_json::from_str(r#"{"type":"activate"}"#).unwrap();
    assert_eq!(message, IpcMessage::Activate { hidden: false });
}
