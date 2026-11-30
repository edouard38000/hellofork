# Sidecar slot

Bundled command-line tools go here, named `<name>-<target-triple>` (Tauri's `externalBin` convention), for example
`yt-dlp-aarch64-apple-darwin` and `yt-dlp-x86_64-pc-windows-msvc.exe`.

The Video import ticket (#11) adds yt-dlp: drop the binaries here, add `"externalBin": ["binaries/yt-dlp"]` under
`bundle` in `src-tauri/tauri.conf.json`, and the built app carries it next to the main executable
(`HelloFork.app/Contents/MacOS/yt-dlp`). `tauri-plugin-shell` (2.x) is already registered in `src/lib.rs`. The
slot stays empty until then: `externalBin` fails the build when a binary is missing.
