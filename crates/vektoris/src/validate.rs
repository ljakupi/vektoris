//! Validating a shot: load, build, map to validator input and run the registered
//! validators.

use std::path::{Path, PathBuf};

use vektoris_assets::catalog::Catalog;
use vektoris_scene::BuiltScene;
use vektoris_schema::ValidShot;
use vektoris_validate::{Report, ValidationInput};

use crate::error::Error;

/// Options for [`validate_shot`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ValidateOptions {
    /// Catalog directory; `None` uses the bundled catalog.
    pub catalog: Option<PathBuf>,
}

/// Loads, builds and validates the shot at `path`.
///
/// # Errors
/// Schema errors (`Error::Schema`, `Error::Invalid`), catalog errors, missing assets
/// (`Error::AssetsMissing`), build errors (`Error::Build`); never for diagnostics, which
/// are returned in the `Report`.
pub fn validate_shot(path: &Path, options: &ValidateOptions) -> Result<Report, Error> {
    let _ = (path, options);
    todo!("#98: validate_shot")
}

/// Maps a validated shot and its built scene to validator input (see issue #98 for the
/// rules).
pub fn validation_input<'a>(
    shot: &ValidShot,
    built: &'a BuiltScene,
    catalog: &Catalog,
) -> ValidationInput<'a> {
    let _ = (shot, built, catalog);
    todo!("#98: validation_input")
}
