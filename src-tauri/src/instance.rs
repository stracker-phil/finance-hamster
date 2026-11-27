//! A new process and the running Hamster: handing a launch over, taking the instance lock, and
//! asking the running app on behalf of a subcommand.

use std::fs::File;
use std::path::Path;
use std::time::Duration;

use crate::ipc::{self, Forward, IpcError, IpcMessage};
use crate::{cli, fail};

const LOCK_NAME: &str = "hamster.lock";
const LOCK_POLL: Duration = Duration::from_millis(200);
const LOCK_POLLS: u32 = 25;

/// Exits when a running instance takes the message; otherwise returns the instance lock, held for the
/// app's lifetime so two launches that both find no listener can't both start. A lock that cannot be taken
/// at all ends the launch: without it a second process could open and repair the data beside the app.
pub fn forward_or_lock(config_dir: &Path, socket: &Path, message: &IpcMessage) -> File {
    forward(socket, message);
    match lock_instance(config_dir) {
        Ok(Some(lock)) => lock,
        Ok(None) => wait_for_instance(config_dir, socket, message),
        Err(e) => fail(&format!("Cannot lock the Hamster instance: {e}")),
    }
}

/// `None` when another process holds the lock.
fn lock_instance(dir: &Path) -> std::io::Result<Option<File>> {
    let file = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join(LOCK_NAME))?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(std::fs::TryLockError::WouldBlock) => Ok(None),
        Err(std::fs::TryLockError::Error(e)) => Err(e),
    }
}

/// Exits when a running instance answers or refuses the message; returns when none is listening.
fn forward(socket: &Path, message: &IpcMessage) {
    match ipc::try_forward(socket, message) {
        Ok(Forward::Delivered) => std::process::exit(0),
        Ok(Forward::NoInstance) => {}
        Ok(Forward::Rejected) => fail("The running Hamster did not accept the request"),
        Err(e) => fail(&format!("Could not reach the running Hamster: {e}")),
    }
}

/// The lock holder may still be starting up and not listen yet, or be quitting; the lock is taken once it is
/// free.
fn wait_for_instance(config_dir: &Path, socket: &Path, message: &IpcMessage) -> File {
    for _ in 0..LOCK_POLLS {
        std::thread::sleep(LOCK_POLL);
        forward(socket, message);
        if let Ok(Some(lock)) = lock_instance(config_dir) {
            return lock;
        }
    }
    fail("Another Hamster is starting but does not answer")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::temp_config_dir;

    #[test]
    fn a_folder_that_does_not_exist_cannot_be_locked() {
        let dir = temp_config_dir();
        assert!(lock_instance(&dir.path().join("missing")).is_err());
    }

    #[test]
    fn the_lock_is_held_by_one_process_until_it_is_dropped() {
        let dir = temp_config_dir();

        let first = lock_instance(dir.path()).unwrap();
        assert!(first.is_some());
        assert!(lock_instance(dir.path()).unwrap().is_none());

        drop(first);
        assert!(lock_instance(dir.path()).unwrap().is_some());
    }
}

/// Sends a subcommand's message to the running app and prints its answer; returns the exit code, or
/// `None` when nothing listens.
pub fn ask(socket: &Path, message: &IpcMessage, json: bool) -> Option<i32> {
    let reply = match ipc::request(socket, message.clone()) {
        Ok(Some(reply)) => reply,
        Ok(None) => return None,
        Err(e) => fail(&format!("Could not reach the running Hamster: {e}")),
    };
    Some(answer_here(message, reply.into_result(), json))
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
