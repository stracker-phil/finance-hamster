//! The tax year page and the answers to the year's questions.

pub mod answers;
pub mod close;
pub mod commands;
mod drift;
pub mod entries;
pub mod estimate;
pub mod evidence;
pub mod facts;
pub mod form;
pub mod hidden;
#[cfg(test)]
mod months_tests;
pub mod notes;
pub mod notes_commands;
pub mod page;
mod payments;
pub mod report;
mod rows;
pub mod summary;
#[cfg(test)]
pub(crate) mod tests;
pub mod year_notes;
