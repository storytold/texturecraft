//! The starter environments whose image file is in the install's starter folder, looked up once per folder

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use texturecraft_engine::core::project::ENVIRONMENTS;
use texturecraft_engine::core::starter_environment::{STARTER_ENVIRONMENTS, StarterEnvironment};
use texturecraft_engine::starter_environment_loader::environment_path;

/// The starter environments found in the folder last asked about; another folder is looked up again
#[derive(Default)]
pub struct InstalledStarterEnvironments {
    found: RefCell<Option<(Option<PathBuf>, Vec<&'static StarterEnvironment>)>>,
}

impl InstalledStarterEnvironments {
    /// The starter environments whose file is in starter folder `dir`, in menu order (none without a folder)
    pub fn in_folder(&self, dir: Option<&Path>) -> Vec<&'static StarterEnvironment> {
        let mut found = self.found.borrow_mut();
        if let Some((seen, entries)) = found.as_ref()
            && seen.as_deref() == dir
        {
            return entries.clone();
        }

        let entries: Vec<_> = STARTER_ENVIRONMENTS.iter().filter(|entry| dir.is_some_and(|dir| environment_path(dir, entry).is_file())).collect();
        *found = Some((dir.map(Path::to_path_buf), entries.clone()));
        entries
    }

    /// The drawn environments to list beside the `installed` starter ones: none once one is installed (they replace them), else all
    pub fn drawn_listed(installed: &[&StarterEnvironment]) -> &'static [&'static str] {
        if installed.is_empty() { &ENVIRONMENTS } else { &[] }
    }
}
