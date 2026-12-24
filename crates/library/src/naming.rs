//! Creates folders, and gives folders and designs new names.

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

use crate::failure::explain;
use crate::{Library, Move, OnClash};

/// Creates a folder and returns where it is.
pub fn create_folder(parent: &Path, name: &str) -> Result<PathBuf, String> {
    let path = parent.join(check(name)?);
    fs::create_dir(&path).map_err(|error| sentence(&explain(&error)))?;
    Ok(path)
}

/// Makes sure a new name is allowed. Returns it without any spaces around it.
pub fn check_name(name: &str) -> Result<String, String> {
    check(name).map(str::to_owned)
}

impl Library {
    /// Renames a folder or design. A design keeps its extension, so `name`
    /// shouldn't include it.
    pub fn rename(&self, path: &Path, name: &str) -> Result<Move, String> {
        let mut name = check(name)?.to_owned();
        if !path.is_dir()
            && let Some(extension) = path.extension()
        {
            name.push('.');
            name.push_str(&extension.to_string_lossy());
        }
        let item = Move::new(path, path.with_file_name(name));
        if item.from == item.to {
            return Ok(item);
        }
        let mut report = self.move_files(vec![item], OnClash::Refuse);
        match (report.moved.pop(), report.failed.pop()) {
            (Some(moved), _) => Ok(moved),
            (None, Some(failure)) => Err(sentence(&failure.message)),
            (None, None) => Err("Nothing was renamed.".to_owned()),
        }
    }
}

/// Windows' rules apply on every system, because drives get shared. Returns the
/// name without any spaces around it.
pub(crate) fn check(name: &str) -> Result<&str, String> {
    const NOT_ALLOWED: &str = r#"<>:"/\|?*"#;
    // Windows allows 255, but leave room for an extension and a number.
    const MAX_LENGTH: usize = 200;

    let name = name.trim();
    if name.is_empty() {
        return Err("Please type a name.".to_owned());
    }
    if let Some(found) = name.chars().find(|&c| NOT_ALLOWED.contains(c)) {
        return Err(format!("Names can't include {found}"));
    }
    if name.chars().any(char::is_control) {
        return Err("Names can only include letters, numbers and symbols.".to_owned());
    }
    if name.starts_with('.') || name.ends_with('.') {
        return Err("Names can't start or end with a full stop.".to_owned());
    }
    if name.encode_utf16().count() > MAX_LENGTH {
        return Err("This name is too long.".to_owned());
    }
    if is_reserved(name) {
        return Err(format!("Windows doesn't allow the name “{name}”."));
    }
    Ok(name)
}

/// Windows keeps some names for itself, even with an extension, such as
/// "NUL.pes".
pub(crate) fn is_reserved(name: &str) -> bool {
    const RESERVED: [&str; 4] = ["CON", "PRN", "AUX", "NUL"];
    let base = name.split('.').next().unwrap_or(name).trim_end();
    let base = base.to_ascii_uppercase();
    let is_port = (base.starts_with("COM") || base.starts_with("LPT"))
        && base.len() == 4
        && base.ends_with(|c: char| c.is_ascii_digit());
    is_port || RESERVED.contains(&base.as_str())
}

pub(crate) fn sentence(message: &str) -> String {
    let mut chars = message.chars();
    let first = chars.next().map(|c| c.to_uppercase().to_string());
    format!("{}{}.", first.unwrap_or_default(), chars.as_str())
}

/// Files the computer makes for itself, and makes again when needed. They come
/// and go, so they would make identical folders look different.
pub(crate) fn is_system_file(name: &OsStr) -> bool {
    let name = name.to_string_lossy();
    name.starts_with("._") || name == ".DS_Store" || name.eq_ignore_ascii_case("thumbs.db")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_ordinary_names() {
        for name in ["Roses", "Mum's towels (2)", "Été 2026", "Console", "v1.5"] {
            assert_eq!(check(name), Ok(name));
        }
        assert_eq!(check("  Roses "), Ok("Roses"));
    }

    #[test]
    fn refuses_names_that_windows_does_not_allow() {
        let long = "a".repeat(201);
        for name in [
            "",
            "   ",
            "a/b",
            r"a\b",
            "what?",
            "a:b",
            "..",
            ".hidden",
            "end.",
            "con",
            "NUL.old",
            "Lpt1",
            "tab\there",
            &long,
        ] {
            assert!(check(name).is_err(), "{name}");
        }
    }

    #[test]
    fn creates_a_folder_but_not_twice() {
        let root = tempfile::tempdir().unwrap();
        let path = create_folder(root.path(), "Roses").unwrap();
        assert!(path.is_dir());
        assert_eq!(
            create_folder(root.path(), "Roses"),
            Err("There is already something with this name.".to_owned())
        );
    }
}
