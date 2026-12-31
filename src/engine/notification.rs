//! Shows a warning, whose button works as long as the measure waits for it. The
//! only caller of `notify-rust`.

use super::storage::create_private;
use super::warning::Warning;
use crate::NAME;
use crate::i18n::t;
use notify_rust::{Notification, Timeout};
use std::io::{self, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

/// How long a service that shows notifications has to answer.
const ANSWER: Duration = Duration::from_secs(30);
/// How long the button works.
const BUTTON: Duration = Duration::from_secs(120);

const OPEN: &str = "open";

/// Shows `warning`, says so with `on_shown`, and waits for its button, two
/// minutes at most. After that it is shown without the button, which would do
/// nothing. `can_open`: without a display, no window can open, and there is no
/// button at all.
pub fn show(warning: &Warning, can_open: bool, on_shown: &mut dyn FnMut()) -> Result<(), String> {
    let mut notification = Notification::new();
    notification
        .appname(NAME)
        .summary(&warning.title)
        .body(&warning.body)
        .timeout(Timeout::Never);
    if let Some(icon) = icon_file() {
        notification.icon(&icon);
    }
    let plain = notification.clone();
    if can_open {
        // Under these names, a click on the text counts too.
        notification.action("default", t("warning_open"));
        notification.action(OPEN, t("warning_open"));
    }

    // Both can wait for ever for a service that is stuck.
    let (shown, is_shown) = mpsc::channel();
    let (pressed, is_pressed) = mpsc::channel();
    thread::spawn(move || {
        let handle = match notification.show() {
            Ok(handle) => handle,
            Err(error) => return shown.send(Err(error.to_string())),
        };
        shown.send(Ok(handle.id()))?;
        if !can_open {
            return Ok(());
        }
        handle.wait_for_action(|action| {
            let _ = pressed.send([OPEN, "default"].contains(&action));
        });
        Ok(())
    });
    let id = is_shown
        .recv_timeout(ANSWER)
        .map_err(|_| "the notification service does not answer".to_string())??;
    on_shown();
    match is_pressed.recv_timeout(BUTTON) {
        Ok(true) => open_window(warning).map_err(|error| error.to_string()),
        // It was closed.
        Ok(false) | Err(mpsc::RecvTimeoutError::Disconnected) => Ok(()),
        Err(mpsc::RecvTimeoutError::Timeout) => {
            let (done, is_done) = mpsc::channel();
            thread::spawn(move || {
                let _ = plain.clone().id(id).show();
                let _ = done.send(());
            });
            let _ = is_done.recv_timeout(ANSWER);
            Ok(())
        }
    }
}

/// The icon, which a service reads from a file. The notification comes without one when
/// it cannot be written.
fn icon_file() -> Option<String> {
    let file = colony_ui::paths::data_dir(NAME).ok()?.join("icon.png");
    create_private(&file).ok()?.write_all(crate::ICON).ok()?;
    file.into_os_string().into_string().ok()
}

/// Opens the window outside of the service of the measure: systemd ends what is
/// left in it when the measure does.
fn open_window(warning: &Warning) -> io::Result<()> {
    let program = super::schedule::own_program()?;
    let status = window_command(&program, warning)
        .stdin(Stdio::null())
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!("systemd-run: {status}")))
    }
}

fn window_command(program: &Path, warning: &Warning) -> Command {
    let mut command = Command::new("systemd-run");
    command
        .args(["--user", "--collect", "--quiet", "--"])
        .arg(program)
        .arg(&warning.place);
    if let Some(folder) = &warning.folder {
        command.arg("--show").arg(folder);
    }
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_button_opens_the_place_on_the_folder() {
        let mut warning = Warning {
            title: String::new(),
            body: String::new(),
            place: "/home/ada".into(),
            folder: Some("/home/ada/.cache/a b".into()),
        };
        let line = |warning: &Warning| {
            let command = window_command(Path::new("/opt/gigas"), warning);
            let words = command.get_args().map(|word| word.to_str().unwrap());
            words.collect::<Vec<_>>().join("|")
        };
        assert_eq!(
            line(&warning),
            "--user|--collect|--quiet|--|/opt/gigas|/home/ada|--show|/home/ada/.cache/a b"
        );
        warning.folder = None;
        assert!(line(&warning).ends_with("|/opt/gigas|/home/ada"));
    }
}
