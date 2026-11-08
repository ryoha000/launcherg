use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum WorkPathInput {
    Exe { exe_path: String },
    Lnk { lnk_path: String },
}

#[cfg(test)]
#[path = "tests/work_path_input_test.rs"]
mod tests;
