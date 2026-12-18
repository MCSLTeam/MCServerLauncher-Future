//! Scoped filesystem boundary enforcement preventing path traversal and symlink escapes.

use std::fs;
use std::path::{Component, Path, PathBuf};
use thiserror::Error;

/// Errors produced when resolving or accessing paths inside a [`ScopedFs`].
#[derive(Debug, Error)]
pub enum ScopedFsError {
    #[error("path is invalid: {reason}")]
    InvalidPath { reason: &'static str },
    #[error("path escapes scoped root boundary: {path}")]
    PathOutOfBoundary { path: String },
    #[error("filesystem I/O error: {0}")]
    Io(#[from] std::io::Error),
}

/// Filesystem root guard ensuring every resolved path stays strictly inside `root`.
#[derive(Debug, Clone)]
pub struct ScopedFs {
    root: PathBuf,
}

impl ScopedFs {
    /// Create a [`ScopedFs`] bound to the canonicalized `root` directory.
    pub fn new(root: impl AsRef<Path>) -> Result<Self, ScopedFsError> {
        let canonical = fs::canonicalize(root.as_ref())?;
        if !canonical.is_dir() {
            return Err(ScopedFsError::InvalidPath {
                reason: "scoped root must be a directory",
            });
        }
        Ok(Self { root: canonical })
    }

    /// Return the canonicalized root directory path.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Resolve a user-supplied relative path into a canonical absolute path inside `root`.
    ///
    /// - Rejects NUL bytes, absolute paths, Windows prefixes, and parent (`..`) traversal.
    /// - For existing paths, canonicalizes the target directly to block symlink escapes.
    /// - For not-yet-existing targets (e.g. creating a new file/dir), canonicalizes the
    ///   nearest existing ancestor and appends the remaining normal components.
    pub fn resolve(&self, relative: &str) -> Result<PathBuf, ScopedFsError> {
        if relative.contains('\0') {
            return Err(ScopedFsError::InvalidPath {
                reason: "path contains NUL byte",
            });
        }

        let input = Path::new(relative);
        let mut normalized = PathBuf::new();
        for component in input.components() {
            match component {
                Component::CurDir => {}
                Component::Normal(part) => normalized.push(part),
                Component::ParentDir => {
                    return Err(ScopedFsError::PathOutOfBoundary {
                        path: relative.to_owned(),
                    });
                }
                Component::RootDir | Component::Prefix(_) => {
                    return Err(ScopedFsError::PathOutOfBoundary {
                        path: relative.to_owned(),
                    });
                }
            }
        }

        let candidate = self.root.join(&normalized);
        let resolved = if candidate.exists() {
            fs::canonicalize(&candidate)?
        } else {
            // Walk up until we find an existing ancestor so symlinks in parent dirs are caught.
            let mut ancestor = candidate.as_path();
            let mut tail = Vec::new();
            while !ancestor.exists() {
                let Some(file_name) = ancestor.file_name() else {
                    return Err(ScopedFsError::PathOutOfBoundary {
                        path: relative.to_owned(),
                    });
                };
                tail.push(file_name.to_owned());
                let Some(parent) = ancestor.parent() else {
                    return Err(ScopedFsError::PathOutOfBoundary {
                        path: relative.to_owned(),
                    });
                };
                ancestor = parent;
            }
            let mut base = fs::canonicalize(ancestor)?;
            for segment in tail.into_iter().rev() {
                base.push(segment);
            }
            base
        };

        if !resolved.starts_with(&self.root) {
            return Err(ScopedFsError::PathOutOfBoundary {
                path: relative.to_owned(),
            });
        }
        Ok(resolved)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("mcsl_scoped_fs_{label}_{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn allows_valid_nested_and_new_paths() {
        let root = make_temp_dir("valid");
        let fs_guard = ScopedFs::new(&root).unwrap();

        fs::create_dir_all(root.join("worlds/overworld")).unwrap();
        let existing = fs_guard.resolve("worlds/overworld").unwrap();
        assert!(existing.starts_with(fs_guard.root()));

        let future_file = fs_guard.resolve("./worlds/new_dir/level.dat").unwrap();
        assert_eq!(
            future_file,
            fs_guard.root().join("worlds/new_dir/level.dat")
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_traversal_absolute_and_nul() {
        let root = make_temp_dir("reject");
        let fs_guard = ScopedFs::new(&root).unwrap();

        assert!(matches!(
            fs_guard.resolve("../etc/passwd"),
            Err(ScopedFsError::PathOutOfBoundary { .. })
        ));
        assert!(matches!(
            fs_guard.resolve("a/../../b"),
            Err(ScopedFsError::PathOutOfBoundary { .. })
        ));
        assert!(matches!(
            fs_guard.resolve("/etc/passwd"),
            Err(ScopedFsError::PathOutOfBoundary { .. })
        ));
        assert!(matches!(
            fs_guard.resolve("bad\0name.txt"),
            Err(ScopedFsError::InvalidPath { .. })
        ));

        let _ = fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlink_escape() {
        let root = make_temp_dir("symlink_root");
        let outside = make_temp_dir("symlink_outside");
        let link = root.join("escape");
        std::os::unix::fs::symlink(&outside, &link).unwrap();

        let fs_guard = ScopedFs::new(&root).unwrap();
        assert!(matches!(
            fs_guard.resolve("escape"),
            Err(ScopedFsError::PathOutOfBoundary { .. })
        ));
        assert!(matches!(
            fs_guard.resolve("escape/secret.txt"),
            Err(ScopedFsError::PathOutOfBoundary { .. })
        ));

        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&outside);
    }
}
