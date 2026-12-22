//! Slow work away from the window.

use iced::futures::Stream;
use iced::futures::channel::mpsc;

/// Runs `work` on its own thread. The stream gives what it sends and ends when
/// it returns.
pub fn run<Event: Send + 'static>(
    work: impl FnOnce(&mut dyn FnMut(Event)) + Send + 'static,
) -> impl Stream<Item = Event> {
    let (sender, receiver) = mpsc::unbounded();
    std::thread::spawn(move || {
        work(&mut |event| {
            // Nobody listens any more once the window is closed.
            let _ = sender.unbounded_send(event);
        });
    });
    receiver
}
