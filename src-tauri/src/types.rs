//! Checks that the interface agrees with the app about what they send each
//! other. `src/types.ts` is made from the Rust types. To make it again:
//!
//! ```sh
//! UPDATE_TYPES=1 cargo test -p shew-me types
//! ```

use std::collections::BTreeMap;
use std::path::Path;

use shew_library::{
    CleanReport, ClutterFile, ClutterKind, ClutterProgress, ConversionUndone, DeleteReport,
    DuplicatesProgress, FolderCount, Move, MoveReport, OnClash, Places, Progress, Query,
    RemoveFirst, Sameness, ScanProgress, SetToZip, ZipReport, ZipsUndone,
};
use ts_rs::{Config, TS, TypeVisitor};

use crate::commands::{
    ClutterReport, ConvertResult, DesignRead, DuplicatesReport, ExtractRequest, MoveResult,
    OpenFolder, SearchFound, SearchReport, TransferKind,
};

/// Each type, by name, with any types it uses.
struct Types {
    config: Config,
    found: BTreeMap<String, String>,
}

impl TypeVisitor for Types {
    fn visit<T: TS + 'static + ?Sized>(&mut self) {
        // Only our own types have a file. Others, such as lists, may hold some.
        if T::output_path().is_none() {
            T::visit_generics(self);
            return;
        }
        let name = T::ident(&self.config);
        if self.found.contains_key(&name) {
            return;
        }
        let docs = T::docs().unwrap_or_default();
        let text = format!("{docs}export {}\n", T::decl(&self.config));
        self.found.insert(name, text);
        T::visit_dependencies(self);
        T::visit_generics(self);
    }
}

fn typescript() -> String {
    let mut types = Types {
        // JSON has no other kind of number.
        config: Config::new().with_large_int("number"),
        found: BTreeMap::new(),
    };
    macro_rules! visit {
        ($($name:ty),+ $(,)?) => { $(types.visit::<$name>();)+ };
    }
    // Everything a command takes or returns. Whatever they use is added too.
    visit!(
        CleanReport,
        ClutterFile,
        ClutterKind,
        ClutterProgress,
        ClutterReport,
        ConversionUndone,
        ConvertResult,
        DeleteReport,
        DesignRead,
        DuplicatesProgress,
        DuplicatesReport,
        ExtractRequest,
        FolderCount,
        Move,
        MoveReport,
        MoveResult,
        OnClash,
        OpenFolder,
        Places,
        Progress,
        Query,
        RemoveFirst,
        Sameness,
        ScanProgress,
        SearchFound,
        SearchReport,
        TransferKind,
        SetToZip,
        ZipReport,
        ZipsUndone,
    );
    let types: Vec<_> = types.found.into_values().collect();
    format!(
        "// Made from the Rust types by src-tauri/src/types.rs. Don't edit this.\n\n{}",
        types.join("\n")
    )
}

#[test]
fn match_the_interface() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/types.ts");
    let wanted = typescript();
    if std::env::var_os("UPDATE_TYPES").is_some() {
        std::fs::write(&path, &wanted).unwrap();
    }
    let actual = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        // Git can change the line endings on Windows.
        actual.replace("\r\n", "\n") == wanted,
        "src/types.ts is out of date. Run: UPDATE_TYPES=1 cargo test -p shew-me types"
    );
}

#[test]
fn every_command_the_interface_uses_exists() {
    let api = include_str!("../../src/api.ts");
    let app = include_str!("lib.rs");
    // Such as "invoke<Folder[]>('places')".
    let names: Vec<_> = api
        .split("invoke<")
        .skip(1)
        .filter_map(|call| call.split_once(">('")?.1.split('\'').next())
        .collect();
    assert_eq!(names.len(), api.matches("invoke<").count());
    for name in names {
        assert!(app.contains(&format!("commands::{name},")), "{name}");
    }
}
