//! A new process and the running Hamster: handing a launch over, taking the instance lock, and
//! asking the running app on behalf of a subcommand.

use std::path::Path;

use burrow_core::instance::{InstanceLock, Launch, Timeouts};

use crate::ipc::{self, IpcError, IpcMessage};
use crate::{cli, fail};

const LOCK_NAME: &str = "hamster.lock";
const APP_NAME: &str = "Hamster";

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
        Err(e) => fail(&burrow_core::cli::launch_failure(&e, APP_NAME)),
    }
}

/// The instance lock, or `None` when another process holds it.
pub fn lock(config_dir: &Path) -> std::io::Result<Option<InstanceLock>> {
    burrow_core::instance::lock(config_dir, LOCK_NAME)
}

/// Sends a subcommand's message to the running app and prints its answer; returns the exit code, or
/// `None` when nothing listens.
pub fn ask(socket: &Path, message: &IpcMessage, json: bool) -> Option<i32> {
    burrow_core::cli::ask::<_, IpcError>(socket, message, json, ipc::TIMEOUT, cli::reply::render)
        .unwrap_or_else(|e| fail(&e.sentence(APP_NAME)))
}

/// Prints `result` as if the running app had answered `message`; returns the exit code.
pub fn answer_here(
    message: &IpcMessage,
    result: Result<serde_json::Value, IpcError>,
    json: bool,
) -> i32 {
    let (mut out, mut err) = (std::io::stdout(), std::io::stderr());
    burrow_core::cli::answer(
        &mut out,
        &mut err,
        message,
        result,
        json,
        cli::reply::render,
    )
    .unwrap_or_else(|e| fail(&e))
}
