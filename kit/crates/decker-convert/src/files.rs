//! Writing the files of an export in the folder the person chose.

use std::path::{Component, Path};

use crate::ConvertError;

/// Writes one file of the export, making the folders it is in.
pub(crate) fn write(to: &Path, name: &str, content: &[u8]) -> Result<(), ConvertError> {
    // A name with `..` would write outside the folder the person chose.
    if !Path::new(name).components().all(|part| matches!(part, Component::Normal(_))) {
        return Err(ConvertError::Outside(name.to_string()));
    }
    let path = to.join(name);
    let io = |source| ConvertError::Io { path: path.display().to_string(), source };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(io)?;
    }
    std::fs::write(&path, content).map_err(io)
}
