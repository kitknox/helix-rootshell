use std::{collections::HashSet, fs, path::PathBuf};

use crate::{data_dir, workspace_exclude_file, workspace_trust_file};

/// Normalize a workspace path for trust comparison and storage.
///
/// On iOS the app container UUID changes across reinstalls, making absolute
/// paths like `/private/var/mobile/Containers/Data/Application/<UUID>/Documents/repo`
/// unstable. We canonicalize (resolving `/var` → `/private/var`) and then strip the
/// `$HOME` prefix so only the stable suffix (e.g. `repo`) is saved and compared.
fn normalize_trust_path(path: PathBuf) -> PathBuf {
    #[cfg(target_os = "ios")]
    {
        // Stored keys are already home-relative. Resolving them against
        // the current directory can make the same key change between tabs.
        if path.is_relative() {
            return path;
        }
        let canonical = path.canonicalize().unwrap_or(path);
        if let Ok(home_path) = helix_stdx::path::home_dir() {
            let home_canonical = home_path.canonicalize().unwrap_or(home_path);
            if let Ok(relative) = canonical.strip_prefix(&home_canonical) {
                return if relative.as_os_str().is_empty() {
                    PathBuf::from(".")
                } else {
                    relative.to_path_buf()
                };
            }
        }
        canonical
    }
    #[cfg(not(target_os = "ios"))]
    path
}

pub struct WorkspaceTrust {
    trusted: HashSet<PathBuf>,
    excluded: Option<HashSet<PathBuf>>,
}

#[derive(Clone, Copy)]
pub enum TrustStatus {
    Untrusted,
    Trusted,
}

impl WorkspaceTrust {
    /// Loads `WorkspaceTrust`.
    ///
    /// Should be used only when there is a need to change trust status
    /// of a particular workspace.
    ///
    /// For querying trust status of a workspace use `quick_query_workspace()` or
    /// `quick_query_workspace_with_explicit_untrust()`
    pub fn load(with_exclusion: bool) -> Self {
        let mut trusted = HashSet::new();

        match fs::read_to_string(workspace_trust_file()) {
            Ok(workspace_trust_file) => {
                for line in workspace_trust_file.split('\n') {
                    if !line.is_empty() {
                        let path = normalize_trust_path(PathBuf::from(line));
                        trusted.insert(path);
                    }
                }
            }
            Err(e) => log::error!("workspace file couldn't be read: {:?}", e),
        };

        let excluded = if with_exclusion {
            let mut untrusted = HashSet::new();

            match fs::read_to_string(workspace_exclude_file()) {
                Ok(workspace_untrust_file) => {
                    for line in workspace_untrust_file.split('\n') {
                        if !line.is_empty() {
                            let path = normalize_trust_path(PathBuf::from(line));
                            untrusted.insert(path);
                        }
                    }
                }
                Err(e) => log::error!("workspace file couldn't be read: {:?}", e),
            };

            Some(untrusted)
        } else {
            None
        };
        WorkspaceTrust { trusted, excluded }
    }

    fn save(path: PathBuf, entries: &HashSet<PathBuf>) -> std::io::Result<()> {
        use std::io::{Error, ErrorKind, Write};
        fs::create_dir_all(data_dir())?;
        let mut file = tempfile::NamedTempFile::new_in(data_dir())?;
        for entry in entries {
            let value = entry
                .to_str()
                .filter(|s| !s.is_empty() && !s.contains(['\r', '\n']))
                .ok_or_else(|| Error::new(ErrorKind::InvalidInput, "Invalid workspace path"))?;
            writeln!(file, "{value}")?;
        }
        file.persist(path)?;
        Ok(())
    }

    pub fn trust_workspace(&mut self) -> std::io::Result<()> {
        self.trusted
            .insert(normalize_trust_path(crate::find_workspace().0));
        Self::save(workspace_trust_file(), &self.trusted)
    }

    pub fn untrust_workspace(&mut self) -> std::io::Result<()> {
        self.trusted
            .remove(&normalize_trust_path(crate::find_workspace().0));
        Self::save(workspace_trust_file(), &self.trusted)
    }

    pub fn exclude_workspace(&mut self) -> std::io::Result<()> {
        let workspace = normalize_trust_path(crate::find_workspace().0);
        let excluded = self
            .excluded
            .as_mut()
            .ok_or_else(|| std::io::Error::other("Workspace exclusions were not loaded"))?;
        if self.trusted.remove(&workspace) {
            Self::save(workspace_trust_file(), &self.trusted)?;
        }
        excluded.insert(workspace);
        Self::save(workspace_exclude_file(), excluded)
    }
}

#[derive(Default, Clone, Copy, Debug)]
pub enum TrustUntrustStatus {
    DenyAlways,
    #[default]
    DenyOnce,
    AllowAlways,
}

pub fn quick_query_workspace(insecure: bool) -> TrustStatus {
    if insecure {
        return TrustStatus::Trusted;
    }

    let workspace = normalize_trust_path(crate::find_workspace().0);
    match fs::read_to_string(workspace_trust_file()) {
        Ok(workspace_trust_file) => {
            for line in workspace_trust_file.split('\n') {
                if !line.is_empty() && normalize_trust_path(PathBuf::from(line)) == workspace {
                    return TrustStatus::Trusted;
                }
            }
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => (),
        Err(err) => log::error!("workspace file couldn't be read: {err:?}"),
    };
    TrustStatus::Untrusted
}

pub fn quick_query_workspace_with_explicit_untrust(insecure: bool) -> TrustUntrustStatus {
    if insecure {
        return TrustUntrustStatus::AllowAlways;
    }

    let workspace = normalize_trust_path(crate::find_workspace().0);
    match fs::read_to_string(workspace_trust_file()) {
        Ok(workspace_trust_file) => {
            for line in workspace_trust_file.split('\n') {
                if !line.is_empty() && normalize_trust_path(PathBuf::from(line)) == workspace {
                    return TrustUntrustStatus::AllowAlways;
                }
            }
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => (),
        Err(err) => log::error!("workspace_trust file couldn't be read: {err:?}"),
    };

    match fs::read_to_string(workspace_exclude_file()) {
        Ok(workspace_untrust_file) => {
            for line in workspace_untrust_file.split('\n') {
                if !line.is_empty() && normalize_trust_path(PathBuf::from(line)) == workspace {
                    return TrustUntrustStatus::DenyAlways;
                }
            }
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => (),
        Err(err) => log::error!("workspace_untrust file couldn't be read: {err:?}"),
    };
    TrustUntrustStatus::DenyOnce
}
