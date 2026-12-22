#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod app;
mod desktop;
mod engine;
mod i18n;
mod logging;
mod preferences;
mod screens;
mod ui;
mod wording;

use i18n::t_with;
use std::ffi::OsString;
use std::process::ExitCode;

/// The program's name: a proper noun, the same in every language, and the
/// folder its files live in.
pub const NAME: &str = "Gigas";

/// What the command line asks for.
#[derive(Debug, PartialEq)]
enum Cli {
    Window,
    Version,
    Help,
    Unknown(String),
}

/// Reads the first argument after the program name; there is nothing to
/// combine it with.
fn parse_args(mut args: impl Iterator<Item = OsString>) -> Cli {
    let Some(arg) = args.next() else {
        return Cli::Window;
    };
    match arg.to_str() {
        Some("-V" | "--version") => Cli::Version,
        Some("-h" | "--help") => Cli::Help,
        _ => Cli::Unknown(arg.to_string_lossy().into_owned()),
    }
}

/// Exactly `<binary> X.Y.Z`: the release workflow smoke-tests it.
const VERSION_LINE: &str = concat!(env!("CARGO_PKG_NAME"), " ", env!("CARGO_PKG_VERSION"));

fn usage() -> String {
    t_with("usage", &[("bin", env!("CARGO_PKG_NAME")), ("name", NAME)])
}

fn main() -> ExitCode {
    // The system's language until the preferences are read: --help uses it.
    i18n::set_locale(i18n::system_locale());

    // Before the log, the preferences and the window, so these work without a
    // display and leave nothing on the disk.
    let cli = parse_args(std::env::args_os().skip(1));
    #[cfg(windows)]
    if cli != Cli::Window {
        attach_parent_console();
    }
    match cli {
        Cli::Window => {}
        Cli::Version => {
            println!("{VERSION_LINE}");
            return ExitCode::SUCCESS;
        }
        Cli::Help => {
            println!("{VERSION_LINE}\n\n{}", usage());
            return ExitCode::SUCCESS;
        }
        Cli::Unknown(arg) => {
            eprintln!(
                "{}\n\n{}",
                t_with("unknown_argument", &[("arg", &arg)]),
                usage()
            );
            return ExitCode::from(2);
        }
    }

    // The window library would stop with a stack trace.
    #[cfg(target_os = "linux")]
    if !has_display() {
        eprintln!("{}", t_with("no_display", &[("name", NAME)]));
        return ExitCode::FAILURE;
    }
    without_opengl();

    logging::init();
    tracing::info!("{VERSION_LINE}");

    // The Colony fonts: JetBrainsMono Nerd Font for the interface and its
    // glyphs, OpenDyslexic for the accessibility swap, Font Awesome.
    let result = colony_ui::fonts::BYTES
        .into_iter()
        .fold(
            iced::application(app::App::boot, app::App::update, app::App::view),
            |application, font| application.font(font),
        )
        .title(NAME)
        .theme(app::App::theme)
        .subscription(app::App::subscription)
        .default_font(colony_ui::ui_font())
        .window(iced::window::Settings {
            size: ui::look::DRAWN_FOR,
            min_size: Some(iced::Size::new(360.0, 320.0)),
            // What ties the window to its icon and to the user's window rules.
            #[cfg(target_os = "linux")]
            platform_specific: iced::window::settings::PlatformSpecific {
                application_id: env!("CARGO_PKG_NAME").to_string(),
                ..Default::default()
            },
            ..iced::window::Settings::default()
        })
        .run();

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!("cannot open the window: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Whether a Wayland or X11 session is there, by the names its programs read.
#[cfg(target_os = "linux")]
fn has_display() -> bool {
    ["WAYLAND_DISPLAY", "WAYLAND_SOCKET", "DISPLAY"]
        .iter()
        .any(|name| std::env::var_os(name).is_some_and(|value| !value.is_empty()))
}

/// Through OpenGL, iced leaves shapes out or stops: the circle is made of
/// them. A computer without Vulkan gets iced's software renderer instead.
fn without_opengl() {
    const CHOICE: &str = "WGPU_BACKEND";
    if std::env::var_os(CHOICE).is_none() {
        // SAFETY: called at the start of main, before any other thread.
        unsafe { std::env::set_var(CHOICE, "vulkan,metal,dx12") };
    }
}

/// A windowed build starts with no console, so the text of `--version`,
/// `--help` or an error would show nowhere even when a terminal started it.
/// This borrows that terminal's console. Output redirected to a file or a pipe
/// still goes there. Not for a normal launch: a process attached to a console
/// ends with it.
#[cfg(windows)]
fn attach_parent_console() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn AttachConsole(process_id: u32) -> i32;
    }
    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;

    // SAFETY: AttachConsole takes a process ID and touches nothing in this
    // process's memory. Its only failure, no console to attach to, is ignored
    // on purpose.
    unsafe {
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Cli {
        parse_args(args.iter().map(OsString::from))
    }

    #[test]
    fn only_the_known_flags_are_accepted() {
        assert_eq!(parse(&[]), Cli::Window);
        assert_eq!(parse(&["--version"]), Cli::Version);
        assert_eq!(parse(&["-V"]), Cli::Version);
        assert_eq!(parse(&["--help"]), Cli::Help);
        assert_eq!(parse(&["-h"]), Cli::Help);
        assert_eq!(parse(&["--nope"]), Cli::Unknown("--nope".into()));
        assert_eq!(
            parse(&["file.txt", "--version"]),
            Cli::Unknown("file.txt".into())
        );
        assert_eq!(parse(&[""]), Cli::Unknown(String::new()));
    }
}
