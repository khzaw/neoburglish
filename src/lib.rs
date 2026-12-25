//! Turns Burmese typed in Latin letters ("mingalarpar") into Unicode Burmese.
//!
//! The engine considers every way to split the input into syllables and words,
//! then ranks the readings by how natural the spelling is and how common the
//! words are, alone and next to each other. It has no dependencies and does no
//! I/O, so the same code can run natively or in a browser.

mod certainty;
pub mod decode;
pub mod english;
pub mod habits;
pub mod learn;
pub mod model;
pub mod normalize;
pub mod person;
pub mod slips;
pub mod sound;
pub mod spaces;
pub mod spelling;

pub use decode::{Choice, Engine, IN_ENGLISH, Options, Segment, Suggestion};
pub use habits::Habits;
pub use model::Model;
pub use person::Person;
pub use spaces::Spaces;
