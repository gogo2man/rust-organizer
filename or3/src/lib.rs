//! Lotus Organizer 97 `.OR3` reader.
pub mod book;
pub mod ole;
pub mod or3;
pub mod rtf;

pub use book::{read_book, Book};
