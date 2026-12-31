# HybridBrain Companion

HybridBrain is built as a companion mode of the `storagexd-core` Tauri binary. The
installer creates `HybridBrain.exe` and launches it with `--companion`; the
companion provides the tray quick-switcher, opens StorageXD, and restores the
standard Windows shell.

The implementation is in `src-tauri/src/companion.rs`.
