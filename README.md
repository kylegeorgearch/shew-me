# Shew Me

A Windows desktop app for browsing, previewing and organising machine embroidery designs. It is in early development.

Built with Rust, [Tauri](https://tauri.app) and React.

## What it does

- Shows folders of designs as pictures, with their stitch count, size and colours
- Reads PES, DST, HUS, VIP, VP3, JEF, EXP, XXX, SEW and other formats
- Copies, moves, renames and deletes designs and folders, with undo
- Opens a design in the program that normally opens it
- Searches folders by name, stitch count, colours and hoop size
- Converts designs to PES
- Helps clear out files that aren't designs
- Looks inside zip files without unpacking them, and unzips all or part of them

## Getting started

Requires [Rust](https://rustup.rs), Node.js 22 or later, and the [Tauri system requirements](https://tauri.app/start/prerequisites/).

```sh
npm install
npm start          # run the app in development
```

## Checks

| Command | Does |
| ------- | ---- |
| `cargo test --workspace` | Run the Rust tests |
| `cargo clippy --workspace --all-targets -- -D warnings` | Lint the Rust code |
| `cargo fmt --all --check` | Check Rust formatting |
| `npm test` | Run the interface tests |
| `npm run lint` | Lint and check formatting of the interface code |
| `npm run typecheck` | Type-check the interface code |

## Windows installer

See [Building and testing on Windows](docs/windows.md).

## Layout

| Folder | Contains |
| ------ | -------- |
| `crates/design/` | Reads design files. Doesn't depend on Tauri. |
| `crates/library/` | Finds designs on disk and remembers what is in them. Doesn't depend on Tauri. |
| `src-tauri/` | The desktop app: window, file access and commands. |
| `src/` | The React interface. |

## Licence

[MIT](LICENSE)

Work we rely on from other projects is credited in [THIRD_PARTY.md](THIRD_PARTY.md).
