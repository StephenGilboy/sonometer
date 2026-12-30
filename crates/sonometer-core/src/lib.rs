//! Sonometer's rules. Data in, data out: nothing here reads a file, the
//! network, the clock or the environment.

pub mod adapter;
pub mod answer;
pub mod budget;
mod cases;
pub mod catalogue;
mod cost;
mod fields;
pub mod finding;
pub mod list;
pub mod plan;
mod project;
pub mod prompts;
pub mod provider;
pub mod reached;
pub mod records;
pub mod repository;
pub mod results;
pub mod run;
pub mod schedule;
pub mod scoring;
pub mod scripts;
pub mod start;
pub mod statistics;
mod validity;

pub use validity::checks_after;

/// The definition format this version of Sonometer reads.
pub const DEFINITION_FORMAT: u32 = 1;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_definition_format_is_1() {
        assert_eq!(DEFINITION_FORMAT, 1);
    }
}
