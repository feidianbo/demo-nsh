//! Runs the Rust application directly on the machine's native backend.

#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

#[cfg(target_os = "linux")]
use nsh_platform_linux as platform;
#[cfg(target_os = "macos")]
use nsh_platform_macos as platform;
#[cfg(target_os = "windows")]
use nsh_platform_windows as platform;

#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
fn main() -> impl std::process::Termination {
    env_logger::init();
    platform::run_app(
        // The bin target of this package sees only its own lib crate, whose
        // name is the package name with dashes turned into underscores.
        platform::AppSource::Rust(
            platform::Root::of::<demo_nsh::App>()
                // `locales/`, as `build.rs` wrote it: what `t!` reads.
                .translations_json(include_str!(concat!(env!("OUT_DIR"), "/translations.json"))),
        ),
        platform::AppOptions {
            title: "demo-nsh".to_owned(),
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            app_id: "com.example.demonsh".to_owned(),
            size: (900, 640),
            ..Default::default()
        },
    )
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
compile_error!(
    "Run this binary on macOS, Windows or Linux; use the TSX entry with nsh run for iOS and Android."
);
