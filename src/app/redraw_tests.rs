//! From one view to the next, the processor only draws again the places that iced says
//! have changed. What is on screen then has to be what drawing everything gives: no line
//! of the view before and no missing word.

use super::demo::{HOME, Item, app_with, report, tree_of, with_globals};
use super::live::Live;
use super::tests::{named, node};
use super::*;
use iced::Rectangle;
use iced::keyboard::key::Named;
use iced_tiny_skia::Layer;
use iced_tiny_skia::graphics::{Viewport, damage};
use tiny_skia::{Mask, PixmapMut};

struct Screen {
    live: Live,
    viewport: Viewport,
    /// Two pictures that take turns, as in a window: the next one to be drawn still shows
    /// the view before the last.
    pictures: [(Vec<u8>, Vec<Layer>); 2],
}

impl Screen {
    fn new(app: App) -> Self {
        let size = Size::new(app.window.width as u32, app.window.height as u32);
        let mut screen = Self {
            live: Live::new(app),
            viewport: Viewport::with_physical_size(size, 1.0),
            pictures: Default::default(),
        };
        screen.live.draw();
        let picture = (screen.whole(), screen.layers());
        screen.pictures = [picture.clone(), picture];
        screen
    }

    fn layers(&mut self) -> Vec<Layer> {
        self.live.on_the_processor().layers().to_vec()
    }

    fn draw_in(&mut self, pixels: &mut [u8], places: &[Rectangle]) {
        let Size { width, height } = self.viewport.physical_size();
        let ground = self.live.app.theme().palette().background;
        self.live.on_the_processor().draw(
            &mut PixmapMut::from_bytes(pixels, width, height).unwrap(),
            &mut Mask::new(width, height).unwrap(),
            &self.viewport,
            places,
            ground,
        );
    }

    fn whole(&mut self) -> Vec<u8> {
        let Size { width, height } = self.viewport.physical_size();
        let mut pixels = vec![0; (width * height * 4) as usize];
        let everything = Rectangle::with_size(self.viewport.logical_size());
        self.draw_in(&mut pixels, &[everything]);
        pixels
    }

    /// Draws the window again as `present` of iced_tiny_skia does.
    fn go_on(&mut self, told: &str) {
        self.live.draw();
        let (mut pixels, before) = std::mem::take(&mut self.pictures[0]);
        let layers = self.layers();
        let changed = damage::diff(&before, &layers, |layer| vec![layer.bounds], Layer::damage);
        let everything = Rectangle::with_size(self.viewport.logical_size());
        self.draw_in(&mut pixels, &damage::group(changed, everything));
        let whole = self.whole();
        let wrong = pixels.iter().zip(&whole).filter(|(one, two)| one != two);
        assert_eq!(wrong.count(), 0, "after {told}");
        self.pictures[0] = (pixels, layers);
        self.pictures.swap(0, 1);
    }
}

#[test]
fn nothing_of_the_view_before_stays_on_screen() {
    with_globals(|| {
        let work = Item::with("work", 120, vec![Item::of("repo", 120)]);
        let mut report = report(false);
        report.scan.tree = tree_of(HOME.as_ref(), &[work, Item::of("Documents", 40)]);
        report.caches.clear();
        let mut app = app_with(report);
        app.bin.items.clear();
        let work = node(&app, "work");
        let mut screen = Screen::new(app);
        for message in [
            Message::Show(Stage::List),
            Message::Enter(work),
            Message::Tick(work),
            Message::ShowBin,
            Message::CloseSide,
            Message::TogglePreferences,
            Message::TogglePreferences,
        ] {
            let told = format!("{message:?}");
            tests::send(&mut screen.live.app, message);
            screen.go_on(&told);
        }
        // Its message is over everything.
        named(&mut screen.live.app, Named::Delete);
        screen.go_on("Delete");
        tests::send(&mut screen.live.app, Message::ShowBin);
        screen.go_on("the bin");
    });
}
