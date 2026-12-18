# GUIse

GUIse is a Windows desktop launcher. Buttons, terminal tabs, context menus, sections, and a settings page are all defined by JSON files in a config folder. The dashboard layout is computed in Rust.

## Install and build

Requirements (verified on this machine):

| Tool | Version |
| --- | --- |
| Node.js | 24.13.1 (20 or later) with npm 11.8.0 |
| Rust | 1.100.1 stable, `x86_64-pc-windows-msvc` toolchain |
| Visual Studio Build Tools | "Desktop development with C++" workload and Windows SDK |
| WebView2 runtime | Required by Tauri. Preinstalled on current Windows 10 and 11 builds. |

Locked npm packages: `@tauri-apps/cli` 2.13.0, `vite` 8.4.2, `typescript` 6.0.3, `@xterm/xterm` 6.0.0. Rust crates are locked in `src-tauri\Cargo.lock` (Tauri 2, `portable-pty` 0.9.0, `notify` 9.0.0).

Steps (PowerShell, from the repo root):

1. `npm.cmd install`
2. Development run: `npm.cmd run tauri dev`
3. Tests: stop the dev app first, then `cd src-tauri` and `cargo test`
4. Release build: `npm.cmd run tauri build`

Build output is in `src-tauri\target\release`:

- `guise.exe`: portable app. It needs a `configs` folder beside it, which the build copies there.
- `bundle\nsis\GUIse_0.1.0_x64-setup.exe`: NSIS installer.
- `bundle\msi\GUIse_0.1.0_x64_en-US.msi`: MSI installer.

Use `npm.cmd` rather than `npm`, because PowerShell may block `npm.ps1` under the default execution policy.

## Configuration

Configs, app settings (`GUIse.settings.json`), sections, the settings page, and layout rules are documented in [docs/CONFIGURATION.md](docs/CONFIGURATION.md).

A minimal button config, saved as a `.json` file in the config folder:

```json
{ "name": "Hello", "section": "Examples", "run": { "command": "echo hello" } }
```

`configs\examples\hello.json` is this example and is copied next to the exe on build.

## Notes

- Your configs live in `%APPDATA%\com.guise.app\configs`. It is created from the bundled examples on first run and is never overwritten by a reinstall or upgrade. Set `configFolder` to use another folder.
- Windows only.