# demo-nsh

An app written in Rust: its UI is `src/lib.rs`, and `nsh.json` names the root component (`"root": "App"`).

It is a small **Native UI** example that reads as one app on both families of device: it is written once and
picks its layout from the platform idiom it runs on.

```sh
nsh run                      # this machine's backend; --target ios, android, web, macos, linux or windows
nsh check                    # cargo check of the crate, then type checks App.test.tsx
nsh test                     # cargo test, then App.test.tsx: the root tested from TypeScript, headless; --target to run it on a platform
nsh test nsh.json --trace    # headless: what the root mounts, and the time of each commit
nsh package --target web     # or ios, android, macos, linux, windows
```

`nsh run` and `nsh package` mount the root on every platform, the browser included, without QuickJS: the app is Rust
and native code from start to end (in the browser, with NSH's page script). Rust edits rebuild and restart the app.

```sh
cargo run
```

This starts the root directly on the machine's native desktop backend: GTK 4 on Linux, AppKit on macOS, Win32 on
Windows. Install the backend's development libraries before building.

The `nsh` commands build the app's runners from the NSH crates `Cargo.toml` depends on: crates.io's at the version of
the `nsh` you run (keep the `nsh-*` dependencies at that version when you upgrade `nsh`), or an NSH checkout's by path.

## An adaptive Native UI

`src/lib.rs` builds the UI from one set of signals and pages, but wraps it in the shell that suits the device. At the
top of the root, `is_desktop()` chooses which shell mounts — the idiom never changes while the app runs, so this is
read once — while the page a signal selects is rebuilt reactively underneath.

**On a phone** (`Idiom::Phone`: iOS, Android, and a narrow browser) the app follows touch conventions:

- a **bottom tab bar** within thumb reach, one pressable tab per destination, the selected one in the accent colour;
- content that runs **edge to edge** but respects the **safe area** — `pt_safe_area()` under the notch and
  `pb_safe_area()` above the home indicator;
- **large titles** and rows sized for a finger.

**On a desktop** (`Idiom::Desktop`, and a wide browser) the app follows pointer conventions:

- a persistent **left sidebar** (`theme().sidebar`) to navigate, instead of the bottom bar;
- a **header bar** over a **centred column** of content (`max_w(px(720.0))`), so a line never runs too wide to read;
- **hover** feedback (`hover(|s| …)`) on the things a mouse can point at, which a thumb cannot.

Both shells drive the same three pages (Home, Discover, Settings) and the same signals, so a tap on a phone tab and a
click on a desktop sidebar row switch the very same page. The Settings page also carries a `set_color_scheme(...)`
segment that recolours the whole app between light and dark, in the system's own colours (`theme()` tokens).

```
        phone                                   desktop
┌──────────────────────┐   ┌──────────────┬───────────────────────┐
│  Home         (title) │   │ NSH Demo     │  Home            (hdr) │
│                       │   │ ● Home       │  ┌───────────────────┐ │
│   … content …         │   │   Discover   │  │ … centred column… │ │
│                       │   │   Settings   │  └───────────────────┘ │
├──┬────────┬────────┬──┤   └──────────────┴───────────────────────┘
│🏠│   🧭   │   ⚙️  │  │   (safe area insets only apply on a phone)
└──┴────────┴────────┴──┘
```

`App.test.tsx` checks this behaviour headless: the phone tests open the root on the default phone engine and drive
the bottom tab bar and the counter, and the last test opens the *same* root with `{ platform: "macos" }` to drive the
sidebar — proving the two idioms share one UI.

## Languages

The app's text is in English, Simplified Chinese and Japanese, one file per language in `locales/`: `en.yml`,
`zh.yml` and `ja.yml` (rust-i18n's `_version: 1`: a file's name is its language, and every file has the same keys).
`src/lib.rs` names every label by its key, and `t!` reads it in the language the app shows: the first of the user's
languages `locales/` has, else English. Settings › Language picks one instead (`set_locale`) or follows the system
again; the text changes in place, without a restart.

- `zh` is Simplified Chinese: a device's `zh-Hans-CN` and `zh-CN` both fall back to it.
- A key missing in a language falls back to English. A key no language has shows as `<locale>.<key>`, and a
  development build logs it.
- To add a language, copy `locales/en.yml` to `locales/<code>.yml`, translate its text, and add it to `LANGUAGES` in
  `src/lib.rs`, named in itself.

`nsh run`, `nsh test` and `nsh package` read `locales/` themselves. `cargo run` takes it from `build.rs`, which compiles
it to JSON for `src/main.rs`.

## Adding a TSX entry

TSX screens can use the Rust components and modules, with hot reloading for the TSX. The crate's set,
`#[native_module("demo-nsh/native")]` in `src/lib.rs`, already exports `App`. Add an `App.tsx`:

```tsx
import { mount } from "nsh";
import { App } from "demo-nsh/native";

mount(App);
```

then run it with `nsh run App.tsx` (`tsconfig.json` is there for it and the test): a named TSX entry
runs on QuickJS, while `nsh run` alone keeps running the Rust root. The first `nsh build App.tsx` writes the TypeScript
declarations of `demo-nsh/native` into `.nsh/types`. Register more with `registry.register::<…>()` (components),
`registry.module::<…>()` and `registry.class::<…>()`.

NSH-generated files stay in `.nsh/`: runner sources in `.nsh/rust/` and default packages in `.nsh/out/`.
Cargo keeps its normal `target/` directory and respects your existing `CARGO_TARGET_DIR`.

We recommend building with [huacnlee/cargo](https://github.com/huacnlee/cargo), the Cargo NSH is developed with: a
drop-in fork that builds each dependency once for all your projects and Git worktrees and keeps its build directory
under a size limit on its own, with nothing to configure. It builds under `~/.cargo/targets/` and still puts the
binaries in `target/`; it replaces `~/.cargo/bin/cargo`, and its README says how to put rustup's back.

```sh
curl -fsSL https://huacnlee.github.io/cargo/install.sh | sh     # Windows: irm https://huacnlee.github.io/cargo/install.ps1 | iex
```
