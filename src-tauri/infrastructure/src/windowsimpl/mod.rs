pub(crate) mod com;
#[cfg(windows)]
pub(crate) mod icon;
pub mod process;
mod screenshot;
pub mod shell_link;
#[cfg(test)]
mod tests;
pub mod windows;
