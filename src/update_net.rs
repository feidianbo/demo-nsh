//! Network I/O for the app's own update flow.
//!
//! `nsh_core::element::fetch` has no timeout and returns the whole body at
//! once, so a stalled connection leaves "Checking for updates…" on screen
//! forever and cannot show download progress. This module uses `ureq` with
//! bounded timeouts on a blocking thread, streams the APK to disk while
//! reporting bytes received, and verifies its SHA-256 before handing it to
//! Android's package installer.

use std::{
    io::{Read as _, Write as _},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

use nsh_core::element::{Spawned, blocking, spawn};
use sha2::{Digest as _, Sha256};

/// The manifest the packaged updater checks (`nsh.json` `"updater": { "url" }`):
/// the newest GitHub Release's `latest.json` through the gh-proxy.com mirror
/// in mainland China.
pub const UPDATE_MANIFEST: &str =
    "https://gh-proxy.com/https://github.com/feidianbo/demo-nsh/releases/latest/download/latest.json";

/// Where a phone downloads an update whose `latest.json` names no package
/// for it: the newest release's page.
pub const RELEASES_PAGE: &str = "https://github.com/feidianbo/demo-nsh/releases/latest";

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const CHECK_TIMEOUT: Duration = Duration::from_secs(30);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(180);
const READ_TIMEOUT: Duration = Duration::from_secs(20);
const MAX_APK_SIZE: u64 = 200 * 1024 * 1024;
const BUFFER_SIZE: usize = 64 * 1024;

/// Why a check or download did not finish.
#[derive(Debug, Clone)]
pub enum Failure {
    /// The request exceeded its bounded timeout.
    Timeout,
    /// Any other transport, status or integrity error.
    Message(String),
}

impl Failure {
    /// A short technical description for the dialog's detail line.
    pub fn describe(&self) -> String {
        match self {
            Self::Timeout => "the request timed out".to_owned(),
            Self::Message(message) => message.clone(),
        }
    }
}

fn transport(error: ureq::Error) -> Failure {
    match error {
        ureq::Error::Timeout(_) => Failure::Timeout,
        other => Failure::Message(other.to_string()),
    }
}

/// The newest release, as its `latest.json` says.
#[derive(Debug, Clone)]
pub struct Release {
    pub version: String,
    /// The package for this platform (`platforms["android-aarch64"].url`).
    pub url: Option<String>,
    /// The SHA-256 digest of the package, when the manifest gives one.
    pub sha256: Option<String>,
    /// The package's byte size, when the manifest gives one.
    pub size: Option<u64>,
}

fn http_agent(timeout: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_connect(Some(CONNECT_TIMEOUT))
        .timeout_per_read(Some(READ_TIMEOUT))
        .timeout_global(Some(timeout))
        .build()
        .into()
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        out.push(DIGITS[(byte >> 4) as usize] as char);
        out.push(DIGITS[(byte & 0x0f) as usize] as char);
    }
    out
}

/// Reads `latest.json` with bounded timeouts, off the engine thread.
pub fn fetch_latest() -> Result<Release, Failure> {
    let response = http_agent(CHECK_TIMEOUT)
        .get(UPDATE_MANIFEST)
        .header("Accept-Encoding", "identity")
        .call()
        .map_err(transport)?;
    if !response.status().is_success() {
        return Err(Failure::Message(format!("latest.json: HTTP {}", response.status())));
    }
    let body = response
        .into_body()
        .read_to_vec()
        .map_err(|e| Failure::Message(format!("latest.json: {e}")))?;
    let manifest: nsh_core::JsonValue =
        serde_json::from_slice(&body).map_err(|e| Failure::Message(format!("latest.json: {e}")))?;
    let version = manifest
        .get("version")
        .and_then(|v| v.as_str())
        .map(str::to_owned)
        .ok_or_else(|| Failure::Message("latest.json: no \"version\"".to_owned()))?;
    let platform = format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH);
    let entry = manifest
        .get("platforms")
        .and_then(|p| p.get(platform.as_str()));
    let url = entry
        .and_then(|p| p.get("url"))
        .and_then(|v| v.as_str())
        .map(str::to_owned);
    let sha256 = entry
        .and_then(|p| p.get("sha256"))
        .and_then(|v| v.as_str())
        .map(str::to_owned);
    let size = entry.and_then(|p| p.get("size")).and_then(|v| v.as_u64());
    Ok(Release {
        version,
        url,
        sha256,
        size,
    })
}

/// A check in flight, which can be cancelled by closing the dialog.
#[derive(Clone)]
pub struct CheckJob {
    handle: Arc<Mutex<Option<Spawned<Result<Release, Failure>>>>>,
}

impl CheckJob {
    pub fn start() -> Self {
        let task = spawn(async {
            blocking(fetch_latest)
                .await
                .map_err(|e| Failure::Message(format!("latest.json: {e}")))?
        });
        Self {
            handle: Arc::new(Mutex::new(Some(task))),
        }
    }

    pub fn cancel(&self) {
        if let Some(task) = self.handle.lock().unwrap_or_else(|e| e.into_inner()).take() {
            task.cancel();
        }
    }

    /// Whether this is the same job as `other`.
    pub fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.handle, &other.handle)
    }

    pub async fn finish(self) -> Result<Release, Failure> {
        let task = self
            .handle
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
            .ok_or_else(|| Failure::Message("check cancelled".to_owned()))?;
        // The task's own output carries the real failure (timeout, HTTP
        // status, a parse error); never mask it as a cancel.
        task.await
    }
}

/// Streams the APK at `url` into `dir` as `update-<sha256>.apk`, reporting
/// `(received, total)` after each chunk, and verifies its digest and size.
/// The name matches `UpdateApkProvider`'s staged-file rule.
pub fn download_apk(
    url: &str,
    sha256: &str,
    size: Option<u64>,
    dir: &Path,
    on_progress: &Arc<Mutex<Option<(u64, Option<u64>)>>>,
) -> Result<PathBuf, Failure> {
    if sha256.len() != 64
        || !sha256
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    {
        return Err(Failure::Message("invalid SHA-256 digest in latest.json".to_owned()));
    }
    let mut response = http_agent(DOWNLOAD_TIMEOUT)
        .get(url)
        .header("Accept-Encoding", "identity")
        .call()
        .map_err(transport)?;
    if !response.status().is_success() {
        return Err(Failure::Message(format!("download: HTTP {}", response.status())));
    }
    let total = size.or_else(|| {
        response
            .headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse::<u64>().ok())
    });
    if total.is_some_and(|total| total > MAX_APK_SIZE) {
        return Err(Failure::Message("download: package is too large".to_owned()));
    }

    std::fs::create_dir_all(dir).map_err(|e| Failure::Message(format!("cannot create cache directory: {e}")))?;
    let name = format!("update-{sha256}.apk");
    let dest = dir.join(&name);
    let part = dir.join(format!("{name}.part"));
    if dest.is_file() {
        let bytes = std::fs::read(&dest).map_err(|e| Failure::Message(e.to_string()))?;
        if size.is_none_or(|size| bytes.len() as u64 == size)
            && hex(&Sha256::digest(&bytes)) == sha256
        {
            *on_progress.lock().unwrap_or_else(|e| e.into_inner()) =
                Some((bytes.len() as u64, Some(bytes.len() as u64)));
            return Ok(dest);
        }
        let _ = std::fs::remove_file(&dest);
    }
    let _ = std::fs::remove_file(&part);
    let mut file = std::fs::File::create(&part).map_err(|e| Failure::Message(format!("cannot create APK: {e}")))?;
    let mut reader = response
        .body_mut()
        .with_config()
        .limit(MAX_APK_SIZE)
        .reader();
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; BUFFER_SIZE];
    let mut received = 0u64;
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| Failure::Message(format!("download: {e}")))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])
            .map_err(|e| Failure::Message(format!("cannot write APK: {e}")))?;
        hasher.update(&buf[..n]);
        received += n as u64;
        if size.is_some_and(|size| received > size) {
            let _ = std::fs::remove_file(&part);
            return Err(Failure::Message("download: response is larger than expected".to_owned()));
        }
        *on_progress.lock().unwrap_or_else(|e| e.into_inner()) = Some((received, total));
    }
    file.sync_all()
        .map_err(|e| Failure::Message(format!("cannot flush APK: {e}")))?;
    drop(file);
    if hex(&hasher.finalize()) != sha256 {
        let _ = std::fs::remove_file(&part);
        return Err(Failure::Message("download: SHA-256 mismatch".to_owned()));
    }
    if size.is_some_and(|size| received != size) {
        let _ = std::fs::remove_file(&part);
        return Err(Failure::Message("download: truncated response".to_owned()));
    }
    // Read-only, as UpdateApkProvider serves staged APKs.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let _ = std::fs::set_permissions(&part, std::fs::Permissions::from_mode(0o444));
    }
    std::fs::rename(&part, &dest).map_err(|e| Failure::Message(format!("cannot stage APK: {e}")))?;
    Ok(dest)
}

/// An APK download in flight, with live progress and cancellation.
#[derive(Clone)]
pub struct DownloadJob {
    handle: Arc<Mutex<Option<tokio::task::JoinHandle<Result<PathBuf, Failure>>>>>,
    progress: Arc<Mutex<Option<(u64, Option<u64>)>>>,
}

impl DownloadJob {
    pub fn start(url: String, sha256: String, size: Option<u64>, dir: PathBuf) -> Self {
        let progress = Arc::new(Mutex::new(None));
        let task = blocking({
            let progress = progress.clone();
            move || download_apk(&url, &sha256, size, &dir, &progress)
        });
        Self {
            handle: Arc::new(Mutex::new(Some(task))),
            progress,
        }
    }

    pub fn take_progress(&self) -> Option<(u64, Option<u64>)> {
        self.progress
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
    }

    pub fn is_finished(&self) -> bool {
        self.handle
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .is_some_and(|h| h.is_finished())
    }

    pub fn cancel(&self) {
        if let Some(handle) = self.handle.lock().unwrap_or_else(|e| e.into_inner()).take() {
            handle.abort();
        }
    }

    /// Whether this is the same job as `other`.
    pub fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.handle, &other.handle)
    }

    pub async fn finish(self) -> Result<PathBuf, Failure> {
        let handle = self
            .handle
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
            .ok_or_else(|| Failure::Message("download cancelled".to_owned()))?;
        // The task's own output carries the real failure (HTTP status, digest
        // mismatch, write error); never mask it as a cancel.
        handle
            .await
            .map_err(|e| Failure::Message(format!("download: {e}")))?
    }
}

/// What handing the APK to the platform's installer answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallOutcome {
    /// The installer reported `RESULT_OK`: the package was installed.
    Installed,
    /// The user backed out of the installer's screen (`RESULT_CANCELED`).
    /// Only Android has an installer screen to back out of.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    Cancelled,
    /// The installer could not be started or reported a failure. The desktop
    /// installers do not report back, so only Android constructs it.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    Failed(String),
}

/// Hands a verified staged APK to Android's package installer and waits for
/// the installer's answer. Uses the runtime's `FilesProvider`, which serves
/// the app's own cache directory, so no extra content provider or custom
/// permission is needed.
///
/// `with_env` is synchronous, so the intent is built and `start_for_result`
/// is called on this thread; awaiting the returned future is what waits for
/// the installer's answer.
#[cfg(target_os = "android")]
pub fn launch_apk_installer(
    apk: &Path,
) -> Result<
    impl std::future::Future<Output = InstallOutcome> + Send + 'static + use<>,
    String,
> {
    use nsh::{
        activity,
        jni::objects::{JObject, JValue},
        with_env,
    };

    // Intent.FLAG_GRANT_READ_URI_PERMISSION (0x00000001). Not 1 << 17,
    // which is FLAG_ACTIVITY_REORDER_TO_FRONT: without this flag the
    // installer cannot read the content:// URI and exits at once.
    const FLAG_GRANT_READ_URI_PERMISSION: i32 = 1 << 0;
    let apk = apk.to_path_buf();
    with_env(|env| {
        let uri = activity::content_uri(env, &apk)
            .map_err(|_| nsh::jni::errors::Error::NullPtr("content_uri failed"))?
            .ok_or_else(|| nsh::jni::errors::Error::NullPtr("FilesProvider has no URI"))?;
        let action = env.new_string("android.intent.action.VIEW")?;
        let mime = env.new_string("application/vnd.android.package-archive")?;
        let intent = env.new_object(
            "android/content/Intent",
            "(Ljava/lang/String;)V",
            &[JValue::Object(&action)],
        )?;
        env.call_method(
            &intent,
            "setDataAndType",
            "(Landroid/net/Uri;Ljava/lang/String;)Landroid/content/Intent;",
            &[
                JValue::Object(uri.uri.as_obj()),
                JValue::Object(&mime),
            ],
        )?;
        env.call_method(
            &intent,
            "addFlags",
            "(I)Landroid/content/Intent;",
            &[JValue::Int(FLAG_GRANT_READ_URI_PERMISSION)],
        )?;
        // Grant read access across the process boundary as well.
        let null: JObject<'_> = JObject::null();
        let clip = env.call_static_method(
            "android/content/ClipData",
            "newRawUri",
            "(Ljava/lang/CharSequence;Landroid/net/Uri;)Landroid/content/ClipData;",
            &[
                JValue::Object(&null),
                JValue::Object(uri.uri.as_obj()),
            ],
        )?;
        let clip = clip.l()?;
        env.call_method(
            &intent,
            "setClipData",
            "(Landroid/content/ClipData;)V",
            &[JValue::Object(&clip)],
        )?;
        if !activity::can_start(env, &intent) {
            return Err(nsh::jni::errors::Error::NullPtr("no activity can install APKs"));
        }
        // Launch the system installer; its own task shows the install UI.
        // Keep the future: it answers with the installer's result, and the
        // caller waits for it to tell a finished install from a failure.
        // Boxed to a `'static` trait object: `start_for_result`'s future
        // only holds a `oneshot::Receiver`, but Rust 2024's capture rules
        // make its type carry the lifetimes of `env` and `intent`, which do
        // not outlive this closure.
        let launched: std::pin::Pin<
            Box<
                dyn std::future::Future<
                        Output = Result<activity::ActivityResult, activity::ActivityError>,
                    > + Send
                    + 'static,
            >,
        > = Box::pin(activity::start_for_result(env, &intent));
        Ok(launched)
    })
    .map_err(|e| format!("cannot launch Android installer: {e}"))
    .map(|launched| {
        // The installer answers with `RESULT_OK` once the package was
        // installed and `RESULT_CANCELED` when the user backed out of its
        // screen. Anything else is an install that did not happen.
        use nsh::activity::ActivityResult;
        async move {
            match launched.await {
                Ok(ActivityResult { code, .. }) if code == nsh::activity::RESULT_OK => {
                    InstallOutcome::Installed
                }
                Ok(ActivityResult { code, .. }) if code == nsh::activity::RESULT_CANCELED => {
                    InstallOutcome::Cancelled
                }
                Ok(ActivityResult { code, .. }) => {
                    InstallOutcome::Failed(format!("Android installer failed (result {code})"))
                }
                Err(error) => {
                    InstallOutcome::Failed(format!("Android installer failed: {error}"))
                }
            }
        }
    })
}
