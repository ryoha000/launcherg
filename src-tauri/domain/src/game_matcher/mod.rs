pub mod config;
pub mod file_info;
pub mod matcher;
pub mod ngram;
pub mod normalizer;
mod scan_titles;

pub use file_info::*;
pub use matcher::*;
pub use normalizer::*;
pub use scan_titles::{
    has_conflicting_title_variant, registration_title_score, split_installation_annotations,
};
