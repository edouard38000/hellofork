# Sidecar slot

Bundled command-line tools go here, named `<name>-<target-triple>` (Tauri's `externalBin` convention).

**yt-dlp** (Video import, ticket #12). `tauri.conf.json` lists `"externalBin": ["binaries/yt-dlp"]`, so the built
app carries it next to the main executable (`HelloFork.app/Contents/MacOS/yt-dlp`). The binary is not in git:

```sh
scripts/fetch-yt-dlp.sh            # this machine's triple, e.g. yt-dlp-aarch64-apple-darwin
scripts/fetch-yt-dlp.sh x86_64-pc-windows-msvc   # another target
```

The script downloads the pinned yt-dlp release and checks its SHA-256. Run it before `pnpm tauri dev` or
`pnpm tauri build`: `externalBin` fails the build when the binary is missing. The shell finds the sidecar with
`tauri-plugin-shell` and passes its path to the core (`CoreConfig.yt_dlp`); the core starts yt-dlp itself, so the
window has no shell permission.

**ffmpeg** is not bundled: the core downloads a static build into `<app data>/bin/` with the `ffmpeg-sidecar`
crate the first time the app starts (and falls back to an installed ffmpeg if that download fails).

**Release builds** (`.github/workflows/release.yml`) run the same script per target: the macOS universal build needs
`aarch64-apple-darwin`, `x86_64-apple-darwin` and `universal-apple-darwin` (`yt-dlp_macos` is already a universal
binary), Windows needs `x86_64-pc-windows-msvc`. The notarized Mac build signs yt-dlp with `Entitlements.plist`.
