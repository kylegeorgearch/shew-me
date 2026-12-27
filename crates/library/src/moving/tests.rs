use super::files::has_same_contents;
use super::*;
use crate::task::Progress;
use tempfile::TempDir;

/// Two folders, "a" and "b".
fn folders() -> (TempDir, PathBuf, PathBuf) {
    let root = tempfile::tempdir().unwrap();
    let (a, b) = (root.path().join("a"), root.path().join("b"));
    fs::create_dir(&a).unwrap();
    fs::create_dir(&b).unwrap();
    (root, a, b)
}

fn write(folder: &Path, name: &str, contents: &str) -> PathBuf {
    let path = folder.join(name);
    fs::write(&path, contents).unwrap();
    path
}

fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap()
}

#[test]
fn moves_files_and_back_again() {
    let (_root, a, b) = folders();
    let files = [write(&a, "1.pes", "one"), write(&a, "2.pes", "two")];
    let report = move_files(plan(&files, &b), OnClash::Refuse, &Task::default(), |_| {});
    assert!(report.failed.is_empty());
    assert_eq!((names(&a).len(), names(&b).len()), (0, 2));
    assert_eq!(read(&b.join("1.pes")), "one");

    let back = report.moved.into_iter().map(Move::reversed).collect();
    move_files(back, OnClash::Refuse, &Task::default(), |_| {});
    assert_eq!((names(&a).len(), names(&b).len()), (2, 0));
}

#[test]
fn never_overwrites() {
    for (on_clash, failures, expected) in [
        (OnClash::Refuse, 1, vec!["1.pes"]),
        (OnClash::Skip, 0, vec!["1.pes"]),
        (OnClash::KeepBoth, 0, vec!["1 (2).pes", "1.pes"]),
    ] {
        let (_root, a, b) = folders();
        let file = write(&a, "1.pes", "new");
        write(&b, "1.pes", "old");
        let moves = plan(&[file], &b);
        assert_eq!(clashes(&moves), ["1.pes"]);

        let report = move_files(moves, on_clash, &Task::default(), |_| {});
        assert_eq!(report.failed.len(), failures);
        assert_eq!(names(&b), expected);
        assert_eq!(read(&b.join("1.pes")), "old");
        let kept = if on_clash == OnClash::KeepBoth {
            b.join("1 (2).pes")
        } else {
            a.join("1.pes")
        };
        assert_eq!(read(&kept), "new");
    }
}

#[test]
fn finds_the_next_free_number() {
    let (_root, a, b) = folders();
    for name in ["1.pes", "1 (2).pes", "1 (3).pes"] {
        write(&b, name, "old");
    }
    let file = write(&a, "1.pes", "new");
    let report = move_files(
        plan(&[file], &b),
        OnClash::KeepBoth,
        &Task::default(),
        |_| {},
    );
    assert_eq!(report.moved[0].to, b.join("1 (4).pes"));
}

#[test]
fn notices_files_that_want_the_same_name() {
    let (_root, a, b) = folders();
    let root = a.parent().unwrap();
    let files = [write(&a, "x.pes", "1"), write(root, "X.pes", "2")];
    assert_eq!(clashes(&plan(&files, &b)), ["X.pes"]);
}

#[test]
fn leaves_out_files_already_in_the_folder() {
    let (_root, a, _b) = folders();
    let file = write(&a, "1.pes", "one");
    assert_eq!(plan(&[file], &a), []);
}

#[test]
fn a_failure_leaves_nothing_behind_and_does_not_stop_the_rest() {
    let (_root, a, b) = folders();
    let files = [a.join("gone.pes"), write(&a, "1.pes", "one")];
    let report = move_files(plan(&files, &b), OnClash::Refuse, &Task::default(), |_| {});
    assert_eq!(report.failed.len(), 1);
    assert_eq!(names(&b), ["1.pes"]);

    let file = b.join("1.pes");
    let missing = b.join("no such folder");
    let report = move_files(
        plan(&[file], &missing),
        OnClash::Refuse,
        &Task::default(),
        |_| {},
    );
    assert_eq!(report.failed.len(), 1);
    assert_eq!(names(&b), ["1.pes"]);
}

#[test]
fn can_change_only_the_capitals_in_a_name() {
    let (_root, a, _b) = folders();
    let from = write(&a, "rose.pes", "one");
    let to = a.join("Rose.pes");
    let moves = vec![Move::new(from, to)];
    assert!(
        move_files(moves, OnClash::Refuse, &Task::default(), |_| {})
            .failed
            .is_empty()
    );
    assert_eq!(names(&a), ["Rose.pes"]);
    assert_eq!(read(&a.join("Rose.pes")), "one");
}

#[test]
fn moving_between_drives_keeps_the_contents_and_date() {
    let (_root, a, b) = folders();
    let from = write(&a, "1.pes", &"stitches".repeat(50_000));
    let modified = fs::metadata(&from).unwrap().modified().unwrap();
    let to = write(&b, "1.pes", "");
    std::thread::sleep(std::time::Duration::from_millis(20));

    move_between_drives(&from, &to).unwrap();
    assert_eq!((names(&a).len(), names(&b)), (0, vec!["1.pes".to_owned()]));
    assert_eq!(read(&to).len(), 400_000);
    assert_eq!(fs::metadata(&to).unwrap().modified().unwrap(), modified);
}

#[test]
fn a_failed_move_between_drives_keeps_the_original() {
    let (_root, a, b) = folders();
    let from = write(&a, "1.pes", "one");
    assert!(move_between_drives(&from, &b.join("missing/1.pes")).is_err());
    assert_eq!(read(&from), "one");
    assert_eq!(names(&b), Vec::<String>::new());
}

#[cfg(unix)]
#[test]
fn if_the_original_cannot_be_removed_the_copy_is() {
    use std::os::unix::fs::PermissionsExt;
    let (_root, a, b) = folders();
    let from = write(&a, "1.pes", "one");
    let to = write(&b, "1.pes", "");
    fs::set_permissions(&a, fs::Permissions::from_mode(0o555)).unwrap();
    let result = move_between_drives(&from, &to);
    fs::set_permissions(&a, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(result.is_err());
    assert_eq!((names(&a).len(), names(&b).len()), (1, 0));
}

#[test]
fn copies_and_undoes_it() {
    let (_root, a, b) = folders();
    let file = write(&a, "1.pes", "one");
    let report = copy_files(
        plan_copy(&[file], &b),
        OnClash::Refuse,
        &Task::default(),
        |_| {},
    );
    assert_eq!(
        (read(&a.join("1.pes")), read(&b.join("1.pes"))),
        ("one".into(), "one".into())
    );

    let undone = undo_copies(report.moved, &Task::default());
    assert!(undone.failed.is_empty());
    assert_eq!((names(&a), names(&b)), (vec!["1.pes".to_owned()], vec![]));
}

/// A design with two colour lists, and a list that isn't its own.
fn rose(folder: &Path) -> PathBuf {
    write(folder, "Rose.RGB", "colours");
    write(folder, "Rose.col", "more colours");
    write(folder, "Tulip.rgb", "other colours");
    write(folder, "Rose.dst", "design")
}

const ROSE: [&str; 3] = ["Rose.RGB", "Rose.col", "Rose.dst"];

#[test]
fn colour_lists_move_with_their_design_and_back_again() {
    let (_root, a, b) = folders();
    let design = rose(&a);
    // Not part of the move, so undo must leave it there.
    write(&b, "Rose.edr", "somebody else's");
    let report = move_files(
        plan(&[design], &b),
        OnClash::Refuse,
        &Task::default(),
        |_| {},
    );
    assert!(report.failed.is_empty());
    assert_eq!(report.moved.len(), 1);
    assert_eq!(names(&a), ["Tulip.rgb"]);
    assert_eq!(names(&b), ["Rose.RGB", "Rose.col", "Rose.dst", "Rose.edr"]);

    let back = report.moved.into_iter().map(Move::reversed).collect();
    let report = move_files(back, OnClash::Refuse, &Task::default(), |_| {});
    assert!(report.failed.is_empty());
    assert_eq!(names(&a), [&ROSE[..], &["Tulip.rgb"]].concat());
    assert_eq!(names(&b), ["Rose.edr"]);
    assert_eq!(read(&a.join("Rose.RGB")), "colours");
}

#[test]
fn colour_lists_are_copied_with_their_design() {
    let (_root, a, b) = folders();
    let design = rose(&a);
    let copies = plan_copy(&[design], &b);
    let report = copy_files(copies, OnClash::Refuse, &Task::default(), |_| {});
    assert_eq!(names(&b), ROSE);
    assert_eq!(names(&a).len(), 4);

    // Kept if it has changed since.
    write(&b, "Rose.col", "edited");
    let undone = undo_copies(report.moved, &Task::default());
    assert_eq!((undone.moved.len(), undone.failed.len()), (1, 1));
    assert_eq!(names(&b), ["Rose.col"]);
    assert_eq!(names(&a).len(), 4);
}

#[test]
fn a_taken_colour_list_name_counts_as_a_clash() {
    for on_clash in [OnClash::Refuse, OnClash::Skip, OnClash::KeepBoth] {
        let (_root, a, b) = folders();
        let design = rose(&a);
        write(&b, "Rose.rgb", "old");
        let moves = plan(&[design], &b);
        assert_eq!(clashes(&moves), ["Rose.RGB"]);

        let report = move_files(moves, on_clash, &Task::default(), |_| {});
        assert_eq!(read(&b.join("Rose.rgb")), "old");
        if on_clash == OnClash::KeepBoth {
            // Still a matching set.
            let new = ["Rose (2).RGB", "Rose (2).col", "Rose (2).dst"];
            assert_eq!(names(&b), [&new[..], &["Rose.rgb"]].concat());
            assert_eq!(report.moved[0].with.len(), 2);
        } else {
            assert_eq!((names(&a).len(), names(&b).len()), (4, 1));
        }
    }
}

#[test]
fn colour_lists_move_between_drives_too() {
    let (_root, a, b) = folders();
    let item = Move::new(rose(&a), b.join("Rose.dst"));
    let outcome = move_to_other_drive(&item, OnClash::Refuse, &Task::default()).unwrap();
    assert!(matches!(outcome, Outcome::Done(done) if done.with.len() == 2));
    assert_eq!(names(&a), ["Tulip.rgb"]);
    assert_eq!(names(&b), ROSE);
}

#[test]
fn designs_can_share_a_colour_list() {
    let (_root, a, b) = folders();
    let designs = [write(&a, "Rose.dst", "one"), write(&a, "Rose.exp", "two")];
    write(&a, "Rose.rgb", "colours");
    let all = ["Rose.dst", "Rose.exp", "Rose.rgb"];
    let go = |moves| {
        let report = move_files(moves, OnClash::Refuse, &Task::default(), |_| {});
        assert!(report.failed.is_empty());
        report.moved
    };
    let back = |moved: Vec<Move>| moved.into_iter().rev().map(Move::reversed).collect();

    // One at a time. The first leaves the colours for the other.
    let first = go(plan(&designs[..1], &b));
    assert_eq!(names(&a), ["Rose.exp", "Rose.rgb"]);
    assert_eq!(names(&b), ["Rose.dst", "Rose.rgb"]);
    let moves = plan(&designs[1..], &b);
    assert!(clashes(&moves).is_empty());
    let second = go(moves);
    assert_eq!(
        (names(&a), names(&b).as_slice()),
        (vec![], &all.map(String::from)[..])
    );
    go(back(second));
    assert_eq!(names(&a), ["Rose.exp", "Rose.rgb"]);
    assert_eq!(names(&b), ["Rose.dst", "Rose.rgb"]);
    go(back(first));
    assert_eq!(
        (names(&a).as_slice(), names(&b)),
        (&all.map(String::from)[..], vec![])
    );

    // Both together.
    let moves = plan(&designs, &b);
    assert!(clashes(&moves).is_empty());
    let both = go(moves);
    assert_eq!((names(&a).len(), names(&b).len()), (0, 3));
    go(back(both));
    assert_eq!((names(&a).len(), names(&b).len()), (3, 0));
    assert_eq!(read(&a.join("Rose.rgb")), "colours");

    // Copies, including into the same folder.
    for (folder, expected) in [(&b, 3), (&a, 6)] {
        let copies = plan_copy(&designs, folder);
        assert!(clashes(&copies).is_empty());
        let report = copy_files(copies, OnClash::Refuse, &Task::default(), |_| {});
        assert!(report.failed.is_empty());
        assert_eq!(names(folder).len(), expected);
        assert!(
            undo_copies(report.moved, &Task::default())
                .failed
                .is_empty()
        );
        assert_eq!((names(&a).len(), names(&b).len()), (3, 0));
    }
}

#[test]
fn undoing_a_copy_leaves_a_colour_list_that_was_already_there() {
    let (_root, a, b) = folders();
    let design = write(&a, "Rose.dst", "design");
    write(&a, "Rose.rgb", "colours");
    write(&b, "Rose.rgb", "colours");
    let copies = plan_copy(&[design], &b);
    let report = copy_files(copies, OnClash::Refuse, &Task::default(), |_| {});
    assert!(report.failed.is_empty());
    undo_copies(report.moved, &Task::default());
    assert_eq!(names(&b), ["Rose.rgb"]);
}

#[test]
fn only_designs_without_colours_take_a_list_with_them() {
    let (_root, a, b) = folders();
    write(&a, "Rose.rgb", "colours");
    let folder = a.join("Rose.dst");
    fs::create_dir(&folder).unwrap();
    for item in [write(&a, "Rose.pes", "design"), folder] {
        assert!(Move::new(item, b.join("Rose.dst")).with.is_empty());
    }
}

#[test]
fn copying_into_the_same_folder_adds_a_number() {
    let (_root, a, _b) = folders();
    let file = write(&a, "1.pes", "one");
    let copies = plan_copy(&[file], &a);
    assert!(clashes(&copies).is_empty());
    copy_files(copies, OnClash::Refuse, &Task::default(), |_| {});
    assert_eq!(names(&a), ["1 (2).pes", "1.pes"]);
}

#[test]
fn copying_never_overwrites() {
    let (_root, a, b) = folders();
    let file = write(&a, "1.pes", "new");
    write(&b, "1.pes", "old");
    let copies = plan_copy(&[file], &b);
    assert_eq!(clashes(&copies), ["1.pes"]);
    let report = copy_files(copies.clone(), OnClash::Refuse, &Task::default(), |_| {});
    assert_eq!(report.failed.len(), 1);
    assert_eq!(read(&b.join("1.pes")), "old");
    copy_files(copies, OnClash::KeepBoth, &Task::default(), |_| {});
    assert_eq!(read(&b.join("1 (2).pes")), "new");
    assert_eq!(read(&b.join("1.pes")), "old");
}

#[test]
fn undoing_a_copy_never_removes_the_only_version() {
    let (_root, a, b) = folders();
    let original = write(&a, "1.pes", "one");
    let copy = |to: &str| Move::new(&original, b.join(to));
    write(&b, "changed.pes", "two");
    write(&b, "same.pes", "one");
    let itself = Move::new(&original, &original);
    let report = undo_copies(vec![copy("changed.pes"), itself], &Task::default());
    assert_eq!(report.failed.len(), 2);
    assert_eq!(read(&original), "one");

    fs::remove_file(&original).unwrap();
    assert_eq!(
        undo_copies(vec![copy("same.pes")], &Task::default())
            .failed
            .len(),
        1
    );
    assert_eq!(names(&b), ["changed.pes", "same.pes"]);
}

#[test]
fn spots_copies_that_differ() {
    let (_root, a, b) = folders();
    let one = write(&a, "1", "same length!");
    assert!(has_same_contents(&one, &write(&b, "2", "same length!")).unwrap());
    assert!(!has_same_contents(&one, &write(&b, "3", "same length?")).unwrap());
    assert!(!has_same_contents(&one, &write(&b, "4", "shorter")).unwrap());
}

/// "Animals" in folder "a", with a design, a folder and other files.
fn animals(a: &Path) -> PathBuf {
    let animals = a.join("Animals");
    fs::create_dir_all(animals.join("Cats/Empty")).unwrap();
    write(&animals, "hare.pes", "hare");
    write(&animals, ".hidden", "secret");
    write(&animals.join("Cats"), "notes.txt", "notes");
    animals
}

fn assert_animals(folder: &Path) {
    assert_eq!(names(folder), [".hidden", "Cats", "hare.pes"]);
    assert_eq!(names(&folder.join("Cats")), ["Empty", "notes.txt"]);
    assert_eq!(read(&folder.join("hare.pes")), "hare");
    assert_eq!(read(&folder.join(".hidden")), "secret");
    assert_eq!(read(&folder.join("Cats/notes.txt")), "notes");
}

#[test]
fn moves_a_folder_and_back_again() {
    let (_root, a, b) = folders();
    let from = animals(&a);
    let moves = plan(std::slice::from_ref(&from), &b);
    let report = move_files(moves, OnClash::Refuse, &Task::default(), |_| {});
    assert_eq!(report.moved[0].to, b.join("Animals"));
    assert!(names(&a).is_empty());
    assert_animals(&b.join("Animals"));

    let back = plan(&[b.join("Animals")], &a);
    move_files(back, OnClash::Refuse, &Task::default(), |_| {});
    assert!(names(&b).is_empty());
    assert_animals(&from);
}

#[test]
fn moves_a_folder_between_drives() {
    let (_root, a, b) = folders();
    let from = animals(&a);
    folders::move_between_drives(&from, &b.join("Animals"), &Task::default()).unwrap();
    assert!(names(&a).is_empty());
    assert_eq!(names(&b), ["Animals"]);
    assert_animals(&b.join("Animals"));
}

#[test]
fn copies_a_folder_and_undoes_it() {
    let (_root, a, b) = folders();
    let from = animals(&a);
    let report = copy_files(
        plan_copy(std::slice::from_ref(&from), &b),
        OnClash::Refuse,
        &Task::default(),
        |_| {},
    );
    assert_animals(&from);
    assert_animals(&b.join("Animals"));
    assert_eq!(names(&b), ["Animals"]);

    assert!(
        undo_copies(report.moved, &Task::default())
            .failed
            .is_empty()
    );
    assert_animals(&from);
    assert!(names(&b).is_empty());
}

#[test]
fn undo_keeps_a_copied_folder_that_has_changed() {
    let (_root, a, b) = folders();
    let from = animals(&a);
    let copied = copy_files(
        plan_copy(std::slice::from_ref(&from), &b),
        OnClash::Refuse,
        &Task::default(),
        |_| {},
    )
    .moved;
    let extra = write(&b.join("Animals/Cats"), "new.pes", "new");
    assert_eq!(
        undo_copies(copied.clone(), &Task::default()).failed.len(),
        1
    );
    assert_eq!(read(&extra), "new");

    fs::remove_file(&extra).unwrap();
    write(&b.join("Animals"), "hare.pes", "HARE");
    assert_eq!(undo_copies(copied, &Task::default()).failed.len(), 1);
    assert_eq!(read(&b.join("Animals/hare.pes")), "HARE");
}

#[test]
fn never_merges_folders() {
    let (_root, a, b) = folders();
    let from = animals(&a);
    fs::create_dir(b.join("Animals")).unwrap();
    let moves = plan(std::slice::from_ref(&from), &b);
    assert_eq!(clashes(&moves), ["Animals"]);
    assert_eq!(
        move_files(moves.clone(), OnClash::Refuse, &Task::default(), |_| {})
            .failed
            .len(),
        1
    );
    assert!(
        move_files(moves.clone(), OnClash::Skip, &Task::default(), |_| {})
            .moved
            .is_empty()
    );
    assert_animals(&from);

    move_files(moves, OnClash::KeepBoth, &Task::default(), |_| {});
    assert!(names(&b.join("Animals")).is_empty());
    assert_animals(&b.join("Animals (2)"));
}

#[test]
fn copying_a_folder_beside_itself_adds_a_number() {
    let (_root, a, _b) = folders();
    let folder = a.join("Dr. Rose");
    fs::create_dir(&folder).unwrap();
    copy_files(
        plan_copy(&[folder], &a),
        OnClash::Refuse,
        &Task::default(),
        |_| {},
    );
    assert_eq!(names(&a), ["Dr. Rose", "Dr. Rose (2)"]);
}

#[test]
fn a_folder_cannot_go_inside_itself() {
    let (_root, a, _b) = folders();
    let from = animals(&a);
    for target in [from.clone(), from.join("Cats")] {
        let paths = [from.clone()];
        let moved = move_files(
            plan(&paths, &target),
            OnClash::KeepBoth,
            &Task::default(),
            |_| {},
        );
        let copied = copy_files(
            plan_copy(&paths, &target),
            OnClash::KeepBoth,
            &Task::default(),
            |_| {},
        );
        for report in [moved, copied] {
            assert_eq!(report.failed[0].message, "a folder can't go inside itself");
        }
    }
    assert_animals(&from);
}

#[cfg(unix)]
#[test]
fn a_folder_that_cannot_be_copied_whole_is_left_alone() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let (_root, a, b) = folders();
    let from = animals(&a);
    let to = b.join("Animals");
    let link = from.join("Cats/link");
    symlink("/", &link).unwrap();
    assert!(folders::move_between_drives(&from, &to, &Task::default()).is_err());
    fs::remove_file(&link).unwrap();

    // Can't be read.
    let hare = from.join("hare.pes");
    fs::set_permissions(&hare, fs::Permissions::from_mode(0o000)).unwrap();
    assert!(folders::move_between_drives(&from, &to, &Task::default()).is_err());
    fs::set_permissions(&hare, fs::Permissions::from_mode(0o644)).unwrap();

    // Can be copied, but not removed.
    fs::set_permissions(&a, fs::Permissions::from_mode(0o555)).unwrap();
    assert!(folders::move_between_drives(&from, &to, &Task::default()).is_err());
    fs::set_permissions(&a, fs::Permissions::from_mode(0o755)).unwrap();

    assert!(names(&b).is_empty());
    assert_eq!(names(&a), ["Animals"]);
    assert_animals(&from);
}

#[test]
fn copies_protected_files() {
    let (_root, a, b) = folders();
    let file = write(&a, "1.pes", "one");
    let mut permissions = fs::metadata(&file).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&file, permissions).unwrap();
    let report = copy_files(
        plan_copy(&[file], &b),
        OnClash::Refuse,
        &Task::default(),
        |_| {},
    );
    assert!(report.failed.is_empty(), "{:?}", report.failed);
    let copy = fs::metadata(b.join("1.pes")).unwrap();
    assert!(copy.permissions().readonly());
}

#[test]
fn counts_files_and_copies_many_at_once() {
    let (_root, a, b) = folders();
    let mut paths: Vec<_> = (0..100)
        .map(|number| write(&a, &format!("{number}.pes"), &number.to_string()))
        .collect();
    paths.push(animals(&a));
    let task = Task::default();
    let report = copy_files(plan_copy(&paths, &b), OnClash::Refuse, &task, |_| {});
    // In the order they were asked for.
    assert_eq!(
        report
            .moved
            .iter()
            .map(|item| &item.from)
            .collect::<Vec<_>>(),
        paths.iter().collect::<Vec<_>>()
    );
    for number in 0..100 {
        assert_eq!(read(&b.join(format!("{number}.pes"))), number.to_string());
    }
    // Three of them are in the folder.
    let (done, total) = (103, 103);
    assert_eq!(task.progress(), Progress { done, total });
    assert_eq!(names(&b).len(), 101);
}

#[test]
fn cancelling_leaves_no_part_of_a_folder() {
    let (_root, a, b) = folders();
    let from = animals(&a);
    for number in 0..500 {
        write(&from.join("Cats/Empty"), &format!("{number}.pes"), "x");
    }
    let task = Task::default();
    let report = std::thread::scope(|scope| {
        scope.spawn(|| {
            while task.progress().done < 5 {
                std::thread::yield_now();
            }
            task.cancel();
        });
        folders::move_between_drives(&from, &b.join("Animals"), &task)
    });
    assert_eq!(report.unwrap_err().kind(), io::ErrorKind::Interrupted);
    assert!(task.progress().done < 503);
    assert!(names(&b).is_empty());
    assert_eq!(names(&a), ["Animals"]);
    assert_eq!(names(&from.join("Cats/Empty")).len(), 500);

    // Nothing starts once it's cancelled.
    let report = copy_files(plan_copy(&[from], &b), OnClash::Refuse, &task, |_| {});
    assert!(report.cancelled && report.moved.is_empty() && report.failed.is_empty());
    assert!(names(&b).is_empty());
}

#[test]
fn a_colour_list_chosen_with_its_design_only_goes_once() {
    let (_root, a, b) = folders();
    let files = [
        write(&a, "Rose.rgb", "red"),
        write(&a, "Rose.dst", "rose"),
        write(&a, "Lily.rgb", "white"),
    ];
    assert!(clashes(&plan_copy(&files, &b)).is_empty());
    let moves = plan(&files, &b);
    assert!(clashes(&moves).is_empty());
    let report = move_files(moves, OnClash::Refuse, &Task::default(), |_| {});
    assert!(report.failed.is_empty());
    assert_eq!(names(&b), ["Lily.rgb", "Rose.dst", "Rose.rgb"]);
    assert!(names(&a).is_empty());
}
