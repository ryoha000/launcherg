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
    has_conflicting_title_variant, rank_scan_titles, registration_title_score,
    resolve_purchase_title, split_installation_annotations, ScanTitleIndex,
};
