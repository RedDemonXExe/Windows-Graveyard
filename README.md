# StorageXD

StorageXD is a native Windows storage-management desktop application built with Tauri v2,
Rust, React, and TypeScript.

## Project layout

- `src-tauri/` contains the Rust backend and Tauri application.
- `src/` contains the React desktop shell.
- `hybrid-brain/` contains the companion design and integration notes.
- `src-tauri/src/bin/hybrid-brain.rs` is the bundled companion sidecar.
- `assets/` contains application reference assets.

## Development

```sh
npm install
npm run tauri dev
```

The Rust backend exposes `get_system_drives`, `check_companion_integrity`, and
`restore_windows_shell` to the React frontend.

## Windows installer

The Tauri NSIS bundle writes per-user integrity metadata, creates StorageXD shortcuts,
and includes pre-install, post-install, and pre-uninstall hooks under
`src-tauri/windows/hooks.nsh`.
