//! Workspace paths used by tests.

use std::path::{Path, PathBuf};

/// Absolute path of the workspace root (the directory holding the root `Cargo.toml`).
///
/// Resolved from this crate's manifest location, so it points at the worktree the
/// test binary was built from.
pub fn workspace_root() -> PathBuf {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest_dir
        .ancestors()
        .nth(2)
        .map(Path::to_path_buf)
        .unwrap_or_else(|| manifest_dir.to_path_buf())
}

/// Path of a fixture under the workspace `tests/` directory,
/// for example `fixture("conformance/Box.glb")`.
pub fn fixture(relative: impl AsRef<Path>) -> PathBuf {
    workspace_root().join("tests").join(relative)
}

/// The target directory of the current worktree: `CARGO_TARGET_DIR` if set,
/// otherwise `<workspace>/target`. Final artifacts and golden candidates live here,
/// never in the shared build-dir.
pub fn target_dir() -> PathBuf {
    match std::env::var_os("CARGO_TARGET_DIR") {
        Some(dir) => {
            let dir = PathBuf::from(dir);
            if dir.is_absolute() {
                dir
            } else {
                workspace_root().join(dir)
            }
        }
        None => workspace_root().join("target"),
    }
}
