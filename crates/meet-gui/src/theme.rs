//! Design tokens for the parts we paint or style ourselves. The gpui-kit
//! components (sidebar, buttons, ...) use the kit's own theme; these
//! constants cover custom elements (see `components/`) and raw divs, so a
//! restyle touches one file.

/// Accent gradient stops, used by the home banner and available to any
/// future custom-drawn graphics.
pub const ACCENT_A: u32 = 0x89_b4_fa;
pub const ACCENT_B: u32 = 0xcb_a6_f7;

pub const SURFACE: u32 = 0x1e_1e_2e;
/// Card / panel background, one step lighter than the app surface.
pub const SURFACE_2: u32 = 0x25_26_38;
/// Row hover background.
pub const SURFACE_3: u32 = 0x2e_2f_45;
pub const BORDER: u32 = 0x31_32_44;
pub const TEXT: u32 = 0xcd_d6_f4;
pub const MUTED: u32 = 0x7f_84_9c;
pub const ERROR: u32 = 0xf3_8b_a8;
pub const WARNING: u32 = 0xf9_e2_af;
