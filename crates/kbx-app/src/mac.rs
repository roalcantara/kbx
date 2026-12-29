//! What macOS knows: the front app, running Dock apps, installed `.app` bundles, and cached app icons.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use objc2_app_kit::{
    NSApplicationActivationPolicy, NSBitmapImageRep, NSColorRenderingIntent, NSColorSpace, NSImage,
    NSRunningApplication, NSWorkspace,
};
use objc2_foundation::NSString;

/// One running macOS application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunningApp {
    /// Localized display name (e.g. `"Ghostty"`, `"Finder"`).
    pub name: String,
    /// Bundle identifier, when the app has an `Info.plist` (e.g. `"com.mitchellh.ghostty"`).
    pub bundle: Option<String>,
}

/// The frontmost application right now. Must be called on the main thread.
#[must_use]
pub fn front_app() -> Option<RunningApp> {
    let workspace = NSWorkspace::sharedWorkspace();
    let app = workspace.frontmostApplication()?;
    running_app(&app)
}

/// Running applications that have a Dock icon (`NSApplicationActivationPolicyRegular`).
/// Must be called on the main thread.
#[must_use]
pub fn running_apps() -> Vec<RunningApp> {
    let workspace = NSWorkspace::sharedWorkspace();
    workspace
        .runningApplications()
        .iter()
        .filter(|app| app.activationPolicy() == NSApplicationActivationPolicy::Regular)
        .filter_map(|app| running_app(&app))
        .collect()
}

/// The standard macOS folders where `.app` bundles live.
#[must_use]
pub fn application_folders() -> Vec<PathBuf> {
    let mut folders = vec![
        PathBuf::from("/Applications"),
        PathBuf::from("/System/Applications"),
        PathBuf::from("/System/Applications/Utilities"),
    ];
    if let Some(home) = dirs::home_dir() {
        folders.push(home.join("Applications"));
    }
    folders
}

/// Lowercased bundle names of the `.app` entries found directly inside `folders`.
/// Missing or unreadable folders are ignored.
#[must_use]
pub fn installed_apps(folders: &[PathBuf]) -> BTreeSet<String> {
    let mut apps = BTreeSet::new();
    for folder in folders {
        let Ok(entries) = fs::read_dir(folder) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("app"))
                && let Some(stem) = path.file_stem().and_then(|s| s.to_str())
            {
                apps.insert(stem.to_lowercase());
            }
        }
    }
    apps
}

/// Returns the cached 64 px PNG icon for `bundle` inside `dir`, rendering it from `AppKit` via
/// `/usr/bin/sips` on first request. Safe to call off the main thread.
#[must_use]
pub fn icon(bundle: &str, dir: &Path) -> Option<PathBuf> {
    if !is_safe_bundle(bundle) {
        return None;
    }
    let dest = dir.join(format!("{bundle}.png"));
    if is_valid_cached_icon(&dest) {
        return Some(dest);
    }

    let workspace = NSWorkspace::sharedWorkspace();
    let bundle_id = NSString::from_str(bundle);
    let url = workspace.URLForApplicationWithBundleIdentifier(&bundle_id)?;
    let app_path = url.path()?;
    let image = workspace.iconForFile(&app_path);
    let tiff = srgb_tiff(&image)?;

    fs::create_dir_all(dir).ok()?;
    let stamp = temp_stamp();
    let tiff_path = dir.join(format!(".{bundle}.{stamp}.tiff"));
    let tmp_png = dir.join(format!(".{bundle}.{stamp}.png"));
    if fs::write(&tiff_path, &tiff).is_err() {
        return None;
    }

    let output = Command::new("/usr/bin/sips")
        .args(["-s", "format", "png", "-Z", "64"])
        .arg(&tiff_path)
        .arg("--out")
        .arg(&tmp_png)
        .output();
    let _ = fs::remove_file(&tiff_path);

    let ok = output.is_ok_and(|out| out.status.success()) && tmp_png.is_file();
    if !ok {
        let _ = fs::remove_file(&tmp_png);
        return None;
    }
    if fs::rename(&tmp_png, &dest).is_err() {
        let _ = fs::remove_file(&tmp_png);
        return dest.is_file().then_some(dest);
    }
    Some(dest)
}

/// Converts `image` to a single-representation integer sRGB TIFF: macOS icons can contain
/// 32 representations up to 2048 px in 16-bit floating-point format, which `sips` turns into
/// corrupted 16-bit border noise unless flattened to one integer sRGB bitmap first.
fn srgb_tiff(image: &NSImage) -> Option<Vec<u8>> {
    let reps = image.representations();
    let best = reps
        .iter()
        .find(|rep| rep.pixelsWide() == 128)
        .or_else(|| reps.iter().find(|rep| rep.pixelsWide() == 64));
    if let Some(best) = best {
        for rep in &reps {
            if !std::ptr::eq(
                std::ptr::from_ref::<objc2_app_kit::NSImageRep>(&*rep),
                std::ptr::from_ref::<objc2_app_kit::NSImageRep>(&*best),
            ) {
                image.removeRepresentation(&rep);
            }
        }
        image.setSize(best.size());
    }
    let raw = image.TIFFRepresentation()?;
    let bitmap = NSBitmapImageRep::imageRepWithData(&raw)?;
    let srgb = bitmap
        .bitmapImageRepByConvertingToColorSpace_renderingIntent(
            &NSColorSpace::sRGBColorSpace(),
            NSColorRenderingIntent::Default,
        )
        .unwrap_or(bitmap);
    Some(srgb.TIFFRepresentation()?.to_vec())
}

/// Whether `path` exists on disk and is not a corrupted 16-bit PNG from an earlier build.
#[must_use]
pub fn is_valid_cached_icon(path: &Path) -> bool {
    path.is_file() && !is_16bit_png(path)
}

/// True when `path` is a valid PNG whose IHDR chunk declares 16-bit samples (broken icons cached
/// before sRGB flattening).
fn is_16bit_png(path: &Path) -> bool {
    let Ok(bytes) = fs::read(path) else {
        return false;
    };
    bytes.len() > 24 && bytes.starts_with(b"\x89PNG\r\n\x1a\n") && bytes[24] == 16
}

fn running_app(app: &NSRunningApplication) -> Option<RunningApp> {
    let name = app.localizedName()?.to_string();
    let bundle = app.bundleIdentifier().map(|id| id.to_string());
    Some(RunningApp { name, bundle })
}

fn is_safe_bundle(bundle: &str) -> bool {
    !bundle.is_empty()
        && !bundle.contains('/')
        && !bundle.contains('\\')
        && !bundle.contains('\0')
        && !bundle.contains("..")
}

fn temp_stamp() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    format!("{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_apps_in_a_folder() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("Notes.app")).unwrap();
        fs::write(dir.path().join("readme.txt"), "ignore").unwrap();
        let missing = dir.path().join("missing-folder");

        let found = installed_apps(&[dir.path().to_path_buf(), missing.clone()]);
        assert_eq!(found, BTreeSet::from(["notes".to_string()]));
        assert!(installed_apps(&[missing]).is_empty());
    }

    #[test]
    fn an_unknown_bundle_has_no_icon() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(icon("com.kbx.no-such-bundle.test", dir.path()), None);
    }

    #[test]
    fn a_cached_icon_is_not_drawn_again() {
        let dir = tempfile::tempdir().unwrap();
        let cached = dir.path().join("com.example.cached.png");
        let sentinel = b"already-cached-png";
        fs::write(&cached, sentinel).unwrap();

        let result = icon("com.example.cached", dir.path());
        assert_eq!(result, Some(cached.clone()));
        assert_eq!(fs::read(&cached).unwrap(), sentinel);
    }

    #[test]
    fn renders_finder_icon_as_8bit_rgba_png() {
        let dir = tempfile::tempdir().unwrap();
        let path = icon("com.apple.finder", dir.path()).expect("Finder is installed on macOS");
        let bytes = fs::read(&path).unwrap();
        assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert_eq!(bytes[24], 8, "PNG bit depth must be 8-bit, not corrupted 16-bit");
        assert_eq!(bytes[25], 6, "PNG color type must be RGBA");
    }
}
