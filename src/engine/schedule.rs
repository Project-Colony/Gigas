//! The systemd user timer that starts `gigas measure` once a day.
//!
//! Colony installs programs outside PATH and may move them, so the service
//! holds the full path of this program, and [`Schedule::install`], called at
//! each launch, writes it again when it changed. Elsewhere than on Linux with
//! systemd there is no schedule, and [`Schedule::state`] says so.

use crate::NAME;
use colony_ui::paths::locate;
use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const SERVICE: &str = "gigas-measure.service";
const TIMER: &str = "gigas-measure.timer";

/// `Persistent`: a computer that was off measures once it is back.
const TIMER_TEXT: &str = "\
[Unit]
Description=Start the daily measure of Gigas

[Timer]
OnCalendar=daily
Persistent=true
RandomizedDelaySec=30min

[Install]
WantedBy=timers.target
";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimerState {
    Active,
    /// Installed, but stopped or disabled by hand.
    Stopped,
    /// Installed for another program file, or by another version.
    Outdated,
    Missing,
    /// This system has no systemd session.
    Unsupported,
}

#[derive(Debug, Clone)]
pub struct Schedule {
    /// The folder of the user's own units.
    folder: PathBuf,
    /// The program that the service starts.
    program: PathBuf,
    systemctl: PathBuf,
}

impl Schedule {
    /// The schedule of this user, for the program that is running.
    pub fn of_user() -> io::Result<Self> {
        // `<config>/Colony/Gigas`, two folders below the config root.
        let config = locate::config_dir(NAME)?;
        let root = config.ancestors().nth(2).unwrap_or(&config);
        Ok(Self {
            folder: root.join("systemd").join("user"),
            program: own_program()?,
            systemctl: "systemctl".into(),
        })
    }

    /// Writes the units if they are missing or different, and starts the timer.
    /// Does nothing that shows when all is well already.
    pub fn install(&self) -> io::Result<()> {
        if self.state() == TimerState::Active {
            return Ok(());
        }
        // Before anything is written: a wrong path makes a dead timer.
        let service = self.service_text()?;
        fs::create_dir_all(&self.folder)?;
        fs::write(self.folder.join(SERVICE), service)?;
        fs::write(self.folder.join(TIMER), TIMER_TEXT)?;
        self.systemctl(&["daemon-reload"])?;
        // `reenable` and not `enable`, which keeps links that lead elsewhere.
        self.systemctl(&["reenable", "--now", TIMER])
    }

    /// Stops the timer and removes the units. A measure under way goes on.
    pub fn remove(&self) -> io::Result<()> {
        if matches!(self.state(), TimerState::Unsupported | TimerState::Missing) {
            return Ok(());
        }
        self.systemctl(&["disable", "--now", TIMER])?;
        for unit in [TIMER, SERVICE] {
            match fs::remove_file(self.folder.join(unit)) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
                _ => {}
            }
        }
        self.systemctl(&["daemon-reload"])
    }

    pub fn state(&self) -> TimerState {
        if !cfg!(target_os = "linux") || self.systemctl(&["show", "--property=Version"]).is_err() {
            return TimerState::Unsupported;
        }
        let holds = |unit: &str, text: &str| {
            fs::read_to_string(self.folder.join(unit)).map(|found| found == text)
        };
        let service = self.service_text().unwrap_or_default();
        // One that runs without being enabled is gone at the next login.
        let runs = || {
            ["is-active", "is-enabled"]
                .iter()
                .all(|question| self.systemctl(&[question, TIMER]).is_ok())
        };
        match (holds(SERVICE, &service), holds(TIMER, TIMER_TEXT)) {
            (Ok(true), Ok(true)) if runs() => TimerState::Active,
            (Ok(true), Ok(true)) => TimerState::Stopped,
            (Err(_), Err(_)) => TimerState::Missing,
            _ => TimerState::Outdated,
        }
    }

    fn systemctl(&self, arguments: &[&str]) -> io::Result<()> {
        let output = Command::new(&self.systemctl)
            .arg("--user")
            .args(arguments)
            .stdin(Stdio::null())
            .output()?;
        if output.status.success() {
            return Ok(());
        }
        let said = String::from_utf8_lossy(&output.stderr);
        let line = arguments.join(" ");
        Err(io::Error::other(format!(
            "systemctl --user {line}: {}",
            said.trim()
        )))
    }

    /// The disk priority is not there: disks without a queue of their own, as
    /// most NVMe ones, do not look at it. Two threads and the processor's idle
    /// time do the same work.
    fn service_text(&self) -> io::Result<String> {
        Ok(format!(
            "\
[Unit]
Description=Gigas, the daily measure of the folders
ConditionACPower=true

[Service]
Type=oneshot
ExecStart={} measure
Nice=19
CPUWeight=idle
",
            quote(&self.program)?
        ))
    }
}

/// Quotes a path for ExecStart. `%` starts a specifier there; `$` is safe, as
/// systemd expands no variable in the name of the program. It refuses the
/// characters below whatever the quoting.
fn quote(program: &Path) -> io::Result<String> {
    program
        .to_str()
        .filter(|text| !text.contains(['\'', '"', '\\', '*', '?', '[', '\n']))
        .map(|text| format!("\"{}\"", text.replace('%', "%%")))
        .ok_or_else(|| {
            let path = program.display();
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("systemd cannot start a program with such a path: {path}"),
            )
        })
}

/// The file of the running program. Linux adds " (deleted)" once an update
/// replaced it; the new version is then at the same place.
pub fn own_program() -> io::Result<PathBuf> {
    let program = env::current_exe()?;
    let replaced = program
        .to_str()
        .and_then(|text| text.strip_suffix(" (deleted)"));
    match replaced {
        Some(replaced) if !program.exists() => Ok(replaced.into()),
        _ => Ok(program),
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use crate::preferences::tests::Folder;
    use std::os::unix::fs::PermissionsExt;

    /// A systemctl that writes down its arguments. The timer is active, or
    /// enabled, while the file of that name exists.
    fn schedule(root: &Path) -> Schedule {
        let systemctl = root.join("systemctl");
        let text = format!(
            "#!/bin/sh\ncd '{}'\necho \"$*\" >> calls\ncase \"$2\" in\n\
             is-active) [ -e active ];;\nis-enabled) [ -e enabled ];;\n\
             reenable) touch active enabled;;\n\
             disable) rm -f active enabled;;\nesac\n",
            root.display()
        );
        fs::write(&systemctl, text).unwrap();
        fs::set_permissions(&systemctl, fs::Permissions::from_mode(0o755)).unwrap();
        // A program that another test starts meanwhile holds the file open for
        // writing until it runs, and nothing can start the file before that.
        let is_busy = || {
            let answer = Command::new(&systemctl).status();
            answer.is_err_and(|error| error.kind() == io::ErrorKind::ExecutableFileBusy)
        };
        while is_busy() {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        Schedule {
            folder: root.join("units"),
            program: "/opt/My $Apps/100%/gigas".into(),
            systemctl,
        }
    }

    #[test]
    fn units_are_written_repaired_and_removed() {
        let root = Folder::new("schedule");
        let root = &root.0;
        let mut schedule = schedule(root);
        let service = || fs::read_to_string(root.join("units").join(SERVICE)).unwrap();
        let calls = || fs::read_to_string(root.join("calls")).unwrap();

        assert_eq!(schedule.state(), TimerState::Missing);
        schedule.install().unwrap();
        assert_eq!(schedule.state(), TimerState::Active);
        assert!(service().contains("ExecStart=\"/opt/My $Apps/100%%/gigas\" measure\n"));
        let expected = "--user daemon-reload\n--user reenable --now gigas-measure.timer\n";
        assert!(calls().contains(expected));

        // Installed again at each launch, it leaves a healthy timer alone.
        fs::remove_file(root.join("calls")).unwrap();
        schedule.install().unwrap();
        assert!(!calls().contains("reenable"));

        for file in ["active", "enabled"] {
            fs::remove_file(root.join(file)).unwrap();
            assert_eq!(schedule.state(), TimerState::Stopped, "not {file}");
            schedule.install().unwrap();
            assert_eq!(schedule.state(), TimerState::Active);
        }

        // The program moved.
        schedule.program = "/home/ada/gigas".into();
        assert_eq!(schedule.state(), TimerState::Outdated);
        schedule.install().unwrap();
        assert!(service().contains("ExecStart=\"/home/ada/gigas\" measure\n"));

        fs::remove_file(root.join("units").join(SERVICE)).unwrap();
        assert_eq!(schedule.state(), TimerState::Outdated, "half of it is left");
        schedule.remove().unwrap();
        assert_eq!(schedule.state(), TimerState::Missing);
        assert_eq!(fs::read_dir(root.join("units")).unwrap().count(), 0);
        schedule.remove().unwrap();
    }

    #[test]
    fn a_path_systemd_refuses_is_an_error_and_writes_nothing() {
        let root = Folder::new("schedule-path");
        let schedule = Schedule {
            program: "/home/ada/it's here/gigas".into(),
            ..schedule(&root.0)
        };
        assert!(schedule.install().is_err());
        assert_eq!(schedule.state(), TimerState::Missing);
    }

    #[test]
    fn without_systemd_nothing_is_written() {
        let root = Folder::new("schedule-none");
        let schedule = Schedule {
            systemctl: root.0.join("no-systemctl"),
            ..schedule(&root.0)
        };
        assert_eq!(schedule.state(), TimerState::Unsupported);
        schedule.remove().unwrap();
        assert!(!root.0.join("units").exists());
    }

    /// systemd reads the two files without a word. Where it is not installed,
    /// their text is still compared above.
    #[test]
    fn systemd_accepts_the_units() {
        let root = Folder::new("schedule-verify");
        let schedule = Schedule {
            program: "/usr/bin/env".into(),
            ..schedule(&root.0)
        };
        schedule.install().unwrap();
        let units = [SERVICE, TIMER].map(|unit| root.0.join("units").join(unit));
        let verify = Command::new("systemd-analyze")
            .args(["--user", "--man=no", "--generators=no", "verify"])
            .args(&units)
            .env("XDG_RUNTIME_DIR", &root.0)
            .output();
        let Ok(output) = verify else {
            eprintln!("systemd-analyze is not here: skipped");
            return;
        };
        let said = String::from_utf8_lossy(&output.stderr);
        let about_ours = said.lines().filter(|line| line.contains("gigas-measure"));
        assert_eq!(about_ours.collect::<Vec<_>>(), Vec::<&str>::new());
    }
}
