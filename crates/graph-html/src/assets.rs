//! The files a page needs, vendored: nothing is fetched from a CDN while a page runs.
//!
//! `vendor/VENDOR.md` says where each came from, its version, its licence and its sha256.
//! A server serves them under one path (`html.graph`'s `document` reads them from
//! `/assets` unless told otherwise):
//!
//! ```ignore
//! match graph_html::assets::get("daisyui.css") {
//!     Some(a) => ([(CONTENT_TYPE, a.content_type)], a.bytes).into_response(),
//!     None => StatusCode::NOT_FOUND.into_response(),
//! }
//! ```
//!
//! Each file is part of the program only if the program names it or calls [`get`].

/// One vendored file.
#[derive(Clone, Copy, Debug)]
pub struct Asset {
    pub name: &'static str,
    pub content_type: &'static str,
    pub bytes: &'static [u8],
}

const CSS: &str = "text/css; charset=utf-8";
const JS: &str = "text/javascript; charset=utf-8";

/// daisyUI's components, every class of them (5.7.50).
pub const DAISYUI_CSS: Asset = Asset { name: "daisyui.css", content_type: CSS, bytes: include_bytes!("../vendor/daisyui.css") };
/// Tailwind's browser build (4.3.5): makes the utility classes a page uses, in the browser.
pub const TAILWIND_JS: Asset = Asset { name: "tailwind-browser.js", content_type: JS, bytes: include_bytes!("../vendor/tailwind-browser.js") };
/// htmx (2.0.11).
pub const HTMX_JS: Asset = Asset { name: "htmx.min.js", content_type: JS, bytes: include_bytes!("../vendor/htmx.min.js") };
/// idiomorph (0.8.0) with its htmx extension `morph`.
pub const IDIOMORPH_EXT_JS: Asset = Asset { name: "idiomorph-ext.min.js", content_type: JS, bytes: include_bytes!("../vendor/idiomorph-ext.min.js") };
/// idiomorph (0.8.0) alone, for a page without htmx (the notebook).
pub const IDIOMORPH_JS: Asset = Asset { name: "idiomorph.min.js", content_type: JS, bytes: include_bytes!("../vendor/idiomorph.min.js") };
/// What carries out [`crate::patch::Command`]s on the page (this crate's own).
pub const GRAPH_PATCH_JS: Asset = Asset { name: "graph-patch.js", content_type: JS, bytes: include_bytes!("../vendor/graph-patch.js") };
/// Vega (5.33.1), Vega-Lite (5.23.0) and vega-embed (6.29.0): what draws a `Plot`.
pub const VEGA_JS: Asset = Asset { name: "vega.min.js", content_type: JS, bytes: include_bytes!("../vendor/vega.min.js") };
pub const VEGA_LITE_JS: Asset = Asset { name: "vega-lite.min.js", content_type: JS, bytes: include_bytes!("../vendor/vega-lite.min.js") };
pub const VEGA_EMBED_JS: Asset = Asset { name: "vega-embed.min.js", content_type: JS, bytes: include_bytes!("../vendor/vega-embed.min.js") };

/// Every vendored file.
pub const ALL: &[Asset] = &[DAISYUI_CSS, TAILWIND_JS, HTMX_JS, IDIOMORPH_EXT_JS, IDIOMORPH_JS, GRAPH_PATCH_JS, VEGA_JS, VEGA_LITE_JS, VEGA_EMBED_JS];

/// The file of this name.
pub fn get(name: &str) -> Option<Asset> {
    ALL.iter().copied().find(|a| a.name == name)
}
