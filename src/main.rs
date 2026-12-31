#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod app;
mod cli;
mod desktop;
mod engine;
mod i18n;
mod logging;
mod preferences;
mod screens;
mod ui;
mod wording;

use std::process::ExitCode;

/// The program's name: a proper noun, the same in every language, and the
/// folder its files live in.
pub const NAME: &str = "Gigas";

/// The icon of the program, for its window and its notifications.
pub const ICON: &[u8] = include_bytes!("../assets/icons/icon.png");

/// The name of the entry that Colony writes in the menu of the desktop. On Wayland a
/// window brings no icon: the desktop takes the one of the entry of this name.
#[cfg(target_os = "linux")]
const DESKTOP_ENTRY: &str = "colony-gigas";

fn main() -> ExitCode {
    // The system's language until the preferences are read: --help uses it.
    i18n::set_locale(i18n::system_locale());

    // Before the log and the window, so these work without a display and leave
    // nothing on the disk.
    let opening = match cli::answer(std::env::args_os().skip(1)) {
        cli::Answer::Window(opening) => opening,
        cli::Answer::Done(code) => return code,
    };

    // The window library would stop with a stack trace.
    #[cfg(target_os = "linux")]
    if !has_display() {
        eprintln!("{}", i18n::t_with("no_display", &[("name", NAME)]));
        return ExitCode::FAILURE;
    }
    choose_renderer();

    logging::init();
    tracing::info!("{}", cli::VERSION_LINE);

    // The Colony fonts: JetBrainsMono Nerd Font for the interface and its
    // glyphs, OpenDyslexic for the accessibility swap, Font Awesome.
    let result = colony_ui::fonts::BYTES
        .into_iter()
        .fold(
            iced::application(
                move || app::App::boot(opening.clone()),
                app::App::update,
                app::App::view,
            ),
            |application, font| application.font(font),
        )
        .title(NAME)
        .theme(app::App::theme)
        .subscription(app::App::subscription)
        .default_font(colony_ui::ui_font())
        .window(iced::window::Settings {
            size: ui::look::DRAWN_FOR,
            min_size: Some(iced::Size::new(360.0, 320.0)),
            icon: window_icon(),
            #[cfg(target_os = "linux")]
            platform_specific: iced::window::settings::PlatformSpecific {
                application_id: DESKTOP_ENTRY.to_string(),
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

/// What Windows and X11 show for the window. It opens without one all the same.
fn window_icon() -> Option<iced::window::Icon> {
    let mut image = png::Decoder::new(std::io::Cursor::new(ICON))
        .read_info()
        .ok()?;
    let mut pixels = vec![0; image.output_buffer_size()?];
    let size = image.next_frame(&mut pixels).ok()?;
    iced::window::icon::from_rgba(pixels, size.width, size.height).ok()
}

/// Whether a Wayland or X11 session is there, by the names its programs read.
#[cfg(target_os = "linux")]
pub fn has_display() -> bool {
    ["WAYLAND_DISPLAY", "WAYLAND_SOCKET", "DISPLAY"]
        .iter()
        .any(|name| std::env::var_os(name).is_some_and(|value| !value.is_empty()))
}

/// Through OpenGL, iced leaves shapes out or stops: the circle is made of
/// them. A computer without Vulkan gets iced's software renderer instead, and so
/// does a user who asked for it. What the session says about it comes first.
fn choose_renderer() {
    const SYSTEMS: &str = "WGPU_BACKEND";
    const RENDERER: &str = "ICED_BACKEND";
    let is_free = |name| std::env::var_os(name).is_none();
    let is_software = || {
        let prefs = preferences::file_path().map(|path| preferences::load(&path));
        prefs.is_some_and(|prefs| prefs.is_ok_and(|prefs| prefs.software_drawing))
    };
    // SAFETY: called at the start of main, before any other thread.
    unsafe {
        if is_free(SYSTEMS) {
            std::env::set_var(SYSTEMS, "vulkan,metal,dx12");
        }
        if is_free(RENDERER) && is_software() {
            std::env::set_var(RENDERER, "tiny-skia");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The file has to be one that [`window_icon`] can read, with four colours of 8 bits.
    #[test]
    fn the_window_has_the_icon_of_the_program() {
        let (pixels, size) = window_icon().unwrap().into_raw();
        assert_eq!((size.width, size.height), (512, 512));
        assert!(pixels.chunks(4).any(|pixel| pixel[3] == 255));
        assert_eq!(pixels[3], 0, "nothing in the corner");
    }
}
