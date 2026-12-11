//! A new process and the running Hamster: handing a launch over, taking the instance lock, and
//! asking the running app on behalf of a subcommand.

use std::path::Path;

use burrow_core::instance::{InstanceLock, Launch, LaunchError, Timeouts};

use crate::ipc::{self, IpcError, IpcMessage};
use crate::{cli, fail};

const LOCK_NAME: &str = "hamster.lock";

/// Exits when a running instance takes the message; otherwise returns the instance lock, held until the
/// process exits so two launches that both find no listener can't both start. A lock that cannot be taken
/// at all ends the launch: without it a second process could open and repair the data beside the app.
pub fn forward_or_lock(
    config_dir: &Path,
    socket: &Path,
    message: &IpcMessage,
) -> &'static InstanceLock {
    let timeouts = Timeouts {
        reply: ipc::TIMEOUT,
        startup: ipc::TIMEOUT,
    };
    match burrow_core::instance::forward_or_lock(config_dir, LOCK_NAME, socket, message, timeouts) {
        Ok(Launch::Forwarded) => std::process::exit(0),
        Ok(Launch::Owner(lock)) => Box::leak(Box::new(lock)),
        Err(LaunchError::Rejected) => fail("The running Hamster did not accept the request"),
        Err(LaunchError::Unreachable(e)) => {
            fail(&format!("Could not reach the running Hamster: {e}"))
        }
        Err(LaunchError::Lock(e)) => fail(&format!("Cannot lock the Hamster instance: {e}")),
        Err(LaunchError::NoAnswer) => fail("Another Hamster is starting but does not answer"),
    }
}

/// The instance lock, or `None` when another process holds it.
pub fn lock(config_dir: &Path) -> std::io::Result<Option<InstanceLock>> {
    burrow_core::instance::lock(config_dir, LOCK_NAME)
}

/// Sends a subcommand's message to the running app and prints its answer; returns the exit code, or
/// `None` when nothing listens.
pub fn ask(socket: &Path, message: &IpcMessage, json: bool) -> Option<i32> {
    match burrow_core::ipc::request(socket, message, ipc::TIMEOUT) {
        Ok(Some(result)) => Some(answer_here(message, result, json)),
        Ok(None) => None,
        Err(e) if burrow_core::ipc::is_unusable_reply(&e) => fail(
            "Could not reach the running Hamster: the running Hamster did not answer the request; it may be older than this command",
        ),
        Err(e) => fail(&format!("Could not reach the running Hamster: {e}")),
    }
}

/// Prints `result` as if the running app had answered `message`; returns the exit code.
pub fn answer_here(
    message: &IpcMessage,
    result: Result<serde_json::Value, IpcError>,
    json: bool,
) -> i32 {
    match result {
        Ok(result) => {
            print_result(message, &result, json);
            0
        }
        Err(e) => {
            print_error(&e, json);
            1
        }
    }
}

fn print_error(error: &IpcError, json: bool) {
    if json {
        println!("{}", serde_json::to_value(error).unwrap_or_default());
    } else {
        eprintln!("{}", error.message);
    }
}

fn print_result(message: &IpcMessage, result: &serde_json::Value, json: bool) {
    if json {
        if !result.is_null() {
            println!("{result}");
        }
        return;
    }
    match cli::reply::render(message, result) {
        Ok(Some(text)) => println!("{text}"),
        Ok(None) => {}
        Err(e) => fail(&e),
    }
}
