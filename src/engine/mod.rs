//! What Gigas knows and does, without any window.
//!
//! [`analysis::start`] reads a folder and gives everything a screen shows:
//! the tree, the known caches and the growth. [`bin`] checks, moves and puts
//! back. Both work on their own thread and answer through a stream, which
//! `iced::Task::run` turns into messages.

pub mod analysis;
pub mod background;
pub mod bin;
pub mod caches;
pub mod calendar;
pub mod culprit;
pub mod disks;
pub mod git;
pub mod history;
mod in_use;
mod links;
pub mod measure;
#[cfg(target_os = "linux")]
pub mod notification;
pub mod places;
pub mod problem;
pub mod protection;
pub mod scan;
pub mod schedule;
pub mod shared;
pub mod storage;
pub mod tree;
pub mod warning;
