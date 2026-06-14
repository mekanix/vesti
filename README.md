# Vesti

A simple RSS/Atom feed reader built with [Rust](https://www.rust-lang.org/) and [Iced](https://iced.rs/).

## Features

- Hierarchical folders for organizing subscriptions
- Add folders and RSS/Atom feeds via modal dialogs
- Browse feeds and articles in a three-pane layout
- View article titles, dates, and content
- Open article links in your default browser
- Refresh feeds on demand
- Dark/Light theme toggle

## Build

```bash
cargo build --release
```

## Run

```bash
cargo run
```

## Usage

1. Use **File → Add Folder** to create folders.
2. Select a folder and use **File → Add Feed** to add an RSS/Atom URL.
3. Select a feed in the folder tree to see its articles.
4. Select an article in the upper-right pane to read it in the lower-right pane.
5. Use **Help → About** for version and GitHub URL.

## Notes

- The root folder is hidden and can only contain subfolders, not feeds.
- Feeds must be added to a subfolder.
- Settings are saved to `~/.config/vesti/config.json` and include the folder tree, feed list, and pane sizes.
- Feed articles are cached in `~/.cache/vesti/data.db` (SQLite) and reloaded on startup.

## License

BSD-2-Clause — see [LICENSE](LICENSE).
