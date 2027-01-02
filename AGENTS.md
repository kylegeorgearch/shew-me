# Agent guide

Shew Me (`shew-me`) is a Windows desktop app for browsing, previewing and organising machine embroidery designs. Think of it as a file explorer that understands sewing files.

## Ownership

You own this codebase. For each feature you write the code, open the pull request, review it and merge it yourself, without waiting for approval.

Ask first before:

- changing the scope or something the user has already decided
- rewriting published history, or deleting work that isn't yours
- changing repository settings or visibility, or publishing a release
- installing tools on the user's machine outside this project

## Starting work

Before any new work, review open Dependabot and security alerts:

```sh
gh pr list --author "app/dependabot"
gh api "repos/{owner}/{repo}/dependabot/alerts?state=open"
gh api "repos/{owner}/{repo}/code-scanning/alerts?state=open"
gh api "repos/{owner}/{repo}/secret-scanning/alerts?state=open"
```

- Deal with what you find first: merge a Dependabot PR once its changes are reviewed and the checks pass on its branch, or fix the alert in its own PR.
- If an alert can't be fixed yet, tell the user why.
- An error saying a feature is disabled or not found is not the same as having no alerts. Tell the user.

## Workflow

1. Work from a GitHub issue. If there isn't one, create it.
2. Branch from an up-to-date `main`: `feat-<issue>-<slug>` or `fix-<issue>-<slug>`.
3. Commit in small steps with plain-English messages ending in the issue number, e.g. `Read colours from PES files (#2)`.
4. Run all the checks locally. There is no CI: GitHub Actions is deliberately not used for now.
5. Open a PR that says what changed, how it was tested and `Closes #<issue>`.
6. Review the full diff as if someone else wrote it, and fix what you find.
7. Merge locally with `git merge --no-ff`, push `main` and delete the branch. GitHub then marks the PR as merged. Don't use GitHub's merge button or `gh pr merge`: they can put the owner's private email address in the public history.

Never commit straight to `main` after the initial setup commit. Never merge with failing checks. Say plainly if something is untested, especially anything that needs a real Windows machine.

## New versions

The (?) button shows the version and what's in each one, from `src/releases.ts`.

- The version number is in `Cargo.toml`, `package.json` and the top of `src/releases.ts`. A test fails if they're different.
- Version 0.1.0 has been released, as a pre-release. Version 0.2.0 has been started, so add to its list.
- Once a version has been released, leave its list alone. Raise the number with the next change the user would notice, and list what's new in plain words.

## Product decisions

- **Stack:** Rust core with a Tauri front end.
- **Platform:** the app runs on Windows. Development is on macOS. Release builds are made by hand.
- **Users:** the main user is not technical, so use plain wording and make mistakes easy to undo.
- **Layout:** folder tree on the left; large thumbnails in the middle, each with stitch count, design size and colours underneath; a details pane on the right that opens when a design is clicked.
- **MVP:** the open issues labelled `mvp`. Folder browsing, details, previews, copying, moving, renaming, deleting, opening designs, search, finding duplicates, zip files, converting to PES, cleaning up files that aren't designs, and reading the common formats are done. What's left is checking it all on Windows and a real USB drive.
- **Converting** makes PES version 1, which every machine that knows PES can read. Colours become the closest Brother ones, because that version has no room for others. Every file is read back and compared before it's saved. Other target formats come later.
- **Cleaning up** never offers sewing files, archives, or colour lists that belong to a design. It refuses folders with parts of the computer in them, and skips folders with programs installed. Nothing is ticked to start with, and only files that have been listed can go. A folder with only hidden system files in it counts as empty, unless it's one of Windows' own. Folders that a clean-up empties are listed afterwards.
- **Duplicates** match exactly to start with. Designs can also be matched by what they look like, up to a number of stitches apart that the user chooses. That compares small pictures without their colours, an area at a time, so that one different letter tells two designs apart. It can still be wrong, so it never offers to select the copies.
- **Sets of duplicates** are shown a set to a row, and the user chooses which sets, or designs in them, to zip, move or delete. Zipping makes one zip file for each set, in a folder called `duplicates` inside the folder that was looked through. When a whole set is zipped or moved, its first design stays unless the user says otherwise. Each zip file is named after the longest part its designs' names share, or `Design 1` and so on, and is checked before the originals go to the Recycle Bin.
- **Zip files** open like folders, but nothing inside one can be changed. Unzipping never replaces anything, and nothing appears until all of it has been unpacked and checked.
- **Later:** the issues labelled `later`, such as rar files and rarer formats.
- **Colour count** means the number of colours used in a design.

## Engineering rules

- **Speed:** a folder may hold thousands of designs. Never block the UI on disk access or parsing. Draw only what is visible, and parse in the background with visible items first.
- **Parsers:** keep them in a library that doesn't depend on Tauri. Every format produces the same design model, so adding one doesn't change the UI.
- **Shared types:** `src/types.ts` is made from the Rust types, so never edit it. A test fails if it's out of date, and says how to make it again.
- **Untrusted input:** design files can be damaged or malicious. A bad file must give an error, never a panic, a hang or a huge memory allocation.
- **User files:** never silently overwrite or lose a file. A move to another drive must copy, verify, then remove the original. Moves must be undoable. A design's colour lists (such as `Rose.rgb` for `Rose.dst`) always go with it. Deleting sends files to the Recycle Bin, and must fail rather than delete permanently.
- **USB drives:** designs live on a USB SSD. Drive letters change and drives get unplugged, so don't identify a drive by its letter.

## Test designs

Real designs are usually copyrighted, so never commit them or upload them to issues or PRs. `.gitignore` blocks them. Tests must pass without them, using designs we generated ourselves in a `tests/fixtures/generated/` folder.

## Privacy

This repository may become public. Keep personal details, private file paths and folder names out of code, docs, issues and PRs.

Don't name commercial products as design references in code, docs, issues, PRs or commit messages. Describe the behaviour we want instead.
