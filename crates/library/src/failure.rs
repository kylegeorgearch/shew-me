//! Says what went wrong with a file.

use std::io;
use std::path::PathBuf;

use serde::Serialize;

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct Failure {
    pub path: PathBuf,
    pub message: String,
}

/// Says what went wrong in plain words.
pub fn explain(error: &io::Error) -> String {
    match error.kind() {
        io::ErrorKind::AlreadyExists => "there is already something with this name".to_owned(),
        io::ErrorKind::NotFound => {
            "it can't be found. It may have been moved, or its drive unplugged".to_owned()
        }
        io::ErrorKind::PermissionDenied => "it's protected, or open in another program".to_owned(),
        io::ErrorKind::StorageFull => "there isn't enough space on the drive".to_owned(),
        io::ErrorKind::ReadOnlyFilesystem => "the drive can't be written to".to_owned(),
        _ => error.to_string(),
    }
}
