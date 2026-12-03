//! App branding: the logo asset plus the asset source that serves it.
//!
//! The logo lives once at the repo root (`assets/logo.svg`) and is embedded
//! into the binary at compile time, so it renders no matter the working
//! directory. Drop a new `logo.svg` into `assets/` and rebuild — that file is
//! the single source of truth for the in-app logo and the OS-level app icon
//! (icns / ico / desktop entry are derived from it at packaging time).

use std::borrow::Cow;

use gpui_kit::{AssetSource, Result, SharedString};

/// Asset path the logo is served under. `svg().path(...)` and
/// `window.paint_svg(...)` both resolve through the app's asset source.
pub const LOGO_ASSET_PATH: &str = "assets/logo.svg";

/// The logo bytes, embedded at compile time from the repo-root `assets/`.
pub const LOGO_SVG: &[u8] = include_bytes!("../../../assets/logo.svg");

/// Asset source for the app: serves the embedded logo and delegates
/// everything else (gpui-component's bundled icon set) to the kit's assets.
pub struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path == LOGO_ASSET_PATH {
            return Ok(Some(Cow::Borrowed(LOGO_SVG)));
        }
        // The kit's source errors on unknown paths; report those as not found.
        Ok(gpui_kit::assets::Assets.load(path).ok().flatten())
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut entries = gpui_kit::assets::Assets.list(path)?;
        if path.is_empty() || LOGO_ASSET_PATH.starts_with(path) {
            entries.push(LOGO_ASSET_PATH.into());
        }
        Ok(entries)
    }
}
