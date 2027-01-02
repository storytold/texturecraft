use std::path::PathBuf;

/// What became of one material of a library
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Its file was written
    Made(PathBuf),
    /// Its file was there already and stays as it is
    Kept(PathBuf),
    /// Nothing was written, and why
    Failed(String),
}
