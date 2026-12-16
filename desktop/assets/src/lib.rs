//! Embedded vector (`league/*`) and pixel-grid (`raster/*`) SVG portraits,
//! marks, Lebowski rug/neon palette tokens, and pre-warmed [`rune::Image`] loaders.
//!
//! All SVGs originate from `~/src/lebaosite/personas/` and `~/src/lebaosite/logos/`
//! and are self-contained (`0` external fonts, scripts, or network links).
//!
//! - **League cuts** (`144×144` and `32×32` smooth vector illustrations) rasterize at
//!   high-DPI supersampled resolution and draw with [`ImageFilter::Linear`].
//! - **Raster cuts** (`32×32` and `24×24` pixel-grid illustrations) rasterize at exact
//!   `1:1` pixel-grid dimensions (`32×32` / `24×24`) and draw with
//!   [`ImageFilter::Nearest`] so whole-integer scales (`32`, `48`, `64`, `96`, `128`, `192` pt)
//!   keep razor-sharp pixel cells without bilinear blur.

use std::sync::Arc;

use rune::{
    Color, El, Image, ImageCache, ImageError, ImageFilter, SurfaceFit, SvgRasterOptions, TextStyle,
    el, svg_rgba_with_options,
};

/// Shared typography scale extending `rune::tok::type_` with `HEADING` and `CAPTION`.
pub mod type_ {
    use super::TextStyle;
    pub use rune::tok::type_::{BODY, LABEL, MONO_CAPTION, SECTION, TITLE};

    /// Compact 11pt medium caption style for telemetry badges, hex rows, and secondary labels.
    pub const CAPTION: TextStyle = TextStyle::new(11.0, 500.0);
    /// Crisp 15pt semibold card and window header style.
    pub const HEADING: TextStyle = TextStyle::new(15.0, 600.0);
}

// --- League smooth vector portraits (144x144 full + 32x32 small cuts) ---
pub const DUDE_SVG: &[u8] = include_bytes!("../svg/league/dude.svg");
pub const DUDE_SMALL_SVG: &[u8] = include_bytes!("../svg/league/dude-small.svg");
pub const WALTER_SVG: &[u8] = include_bytes!("../svg/league/walter.svg");
pub const WALTER_SMALL_SVG: &[u8] = include_bytes!("../svg/league/walter-small.svg");
pub const DONNY_SVG: &[u8] = include_bytes!("../svg/league/donny.svg");
pub const DONNY_SMALL_SVG: &[u8] = include_bytes!("../svg/league/donny-small.svg");

// --- Pixel-grid raster portraits (32x32 + 24x24 optical cuts) ---
pub const DUDE_RASTER_32_SVG: &[u8] = include_bytes!("../svg/raster/dude.svg");
pub const DUDE_RASTER_24_SVG: &[u8] = include_bytes!("../svg/raster/dude-small.svg");
pub const WALTER_RASTER_32_SVG: &[u8] = include_bytes!("../svg/raster/walter.svg");
pub const WALTER_RASTER_24_SVG: &[u8] = include_bytes!("../svg/raster/walter-small.svg");
pub const DONNY_RASTER_32_SVG: &[u8] = include_bytes!("../svg/raster/donny.svg");
pub const DONNY_RASTER_24_SVG: &[u8] = include_bytes!("../svg/raster/donny-small.svg");

// --- Dabaoski symbol marks (128x128) ---
pub const COUNTERPART_SVG: &[u8] = include_bytes!("../svg/marks/counterpart.svg");
pub const DAY_TRIP_SVG: &[u8] = include_bytes!("../svg/marks/day-trip.svg");
pub const SPARE_SVG: &[u8] = include_bytes!("../svg/marks/spare.svg");

/// Character persona from `lebaosite/personas`.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Persona {
    /// The Dude — presence, wink, and at-a-glance status.
    Dude,
    /// Walter Sobchak — embedded engineering, Baochip-1x hardware, wire & vendor diagnostics.
    Walter,
    /// Donny — practical passkeys, PINs, and end-to-end test flows.
    Donny,
}

impl Persona {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Dude => "The Dude",
            Self::Walter => "Walter Sobchak",
            Self::Donny => "Donny",
        }
    }

    pub const fn domain_subtitle(self) -> &'static str {
        match self {
            Self::Dude => "Presence & Wink",
            Self::Walter => "Baochip-1x & Wire",
            Self::Donny => "Passkeys & Flows",
        }
    }
}

/// Visual rendering cut for a persona portrait.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum CutStyle {
    /// Smooth enamel-pin vector illustration (`league/*.svg`), sampled with `ImageFilter::Linear`.
    League,
    /// Scoreboard pixel-grid illustration (`raster/*.svg`), sampled 1:1 with `ImageFilter::Nearest`.
    Raster,
}

impl CutStyle {
    pub const fn filter(self) -> ImageFilter {
        match self {
            Self::League => ImageFilter::Linear,
            Self::Raster => ImageFilter::Nearest,
        }
    }
}

/// Shared dark Lebowski bowling-lane / neon-amber / teal palette tokens.
#[derive(Copy, Clone, Debug)]
pub struct DabaoskiPalette {
    pub bg_deep: Color,
    pub bg_surface: Color,
    pub bg_card: Color,
    pub bg_elevated: Color,
    pub bg_hover: Color,
    pub border: Color,
    pub border_bright: Color,
    pub text: Color,
    pub text_secondary: Color,
    pub text_muted: Color,
    pub wink_amber: Color,
    pub wink_gold: Color,
    pub wink_vermilion: Color,
    pub up_teal: Color,
    pub ok_green: Color,
    pub warn_orange: Color,
    pub err_red: Color,
    pub cream: Color,
}

impl DabaoskiPalette {
    pub fn dark() -> Self {
        Self {
            bg_deep: Color::srgb(0x11101b),
            bg_surface: Color::srgb(0x181626),
            bg_card: Color::srgb(0x201d31),
            bg_elevated: Color::srgb(0x2a2640),
            bg_hover: Color::srgb(0x342f4f),
            border: Color::srgb(0x383354),
            border_bright: Color::srgb(0x554d7d),
            text: Color::srgb(0xfaf4e6),
            text_secondary: Color::srgb(0xc8c0d8),
            text_muted: Color::srgb(0x8c84a3),
            wink_amber: Color::srgb(0xffb648),
            wink_gold: Color::srgb(0xffe07d),
            wink_vermilion: Color::srgb(0xec4925),
            up_teal: Color::srgb(0x4de0c8),
            ok_green: Color::srgb(0x4cd984),
            warn_orange: Color::srgb(0xf79016),
            err_red: Color::srgb(0xff5263),
            cream: Color::srgb(0xfff9e6),
        }
    }
}

/// Synchronously rasterizes an SVG via `rune-svg` at `max_side` pixels and registers
/// the straight-alpha RGBA8 buffer into `cache`, waiting so frame 1 never flashes blank.
pub fn decode_svg_sync(
    cache: &ImageCache,
    svg_bytes: &[u8],
    max_side: u32,
) -> Result<Image, ImageError> {
    let opts = SvgRasterOptions::new(max_side);
    let (w, h, rgba) = svg_rgba_with_options(svg_bytes, &opts)?;
    let img = cache.rgba(w, h, rgba);
    let _ = img.wait();
    img.warm();
    Ok(img)
}

/// Lean pre-warmed Dude-only art bundle for the minimal resident `dabaoski-wink` popup.
#[derive(Clone)]
pub struct WinkArt {
    pub cache: Arc<ImageCache>,
    pub dude_league: Image,
    pub dude_league_small: Image,
    pub dude_raster_32: Image,
    pub dude_raster_24: Image,
    pub day_trip_mark: Image,
}

impl WinkArt {
    /// Synchronously decodes and warms only the Dude SVGs and Day Trip mark so
    /// `dabaoski-wink` starts fast and paints frame 1 immediately upon `Wink`.
    pub fn load_warm(waker: rune::Waker) -> Result<Self, ImageError> {
        let cache = Arc::new(ImageCache::new(waker));
        let dude_league = decode_svg_sync(&cache, DUDE_SVG, 288)?;
        let dude_league_small = decode_svg_sync(&cache, DUDE_SMALL_SVG, 96)?;
        // Exact 1:1 pixel-grid rasterization for nearest-neighbor crispness:
        let dude_raster_32 = decode_svg_sync(&cache, DUDE_RASTER_32_SVG, 32)?;
        let dude_raster_24 = decode_svg_sync(&cache, DUDE_RASTER_24_SVG, 24)?;
        let day_trip_mark = decode_svg_sync(&cache, DAY_TRIP_SVG, 128)?;
        Ok(Self {
            cache,
            dude_league,
            dude_league_small,
            dude_raster_32,
            dude_raster_24,
            day_trip_mark,
        })
    }

    /// Build a Rune element displaying The Dude in `style` at `size_pt` logical points square.
    pub fn dude_el(&self, key: &'static str, style: CutStyle, size_pt: f32) -> El {
        let img = match style {
            CutStyle::League if size_pt <= 40.0 => &self.dude_league_small,
            CutStyle::League => &self.dude_league,
            CutStyle::Raster if size_pt == 24.0 || size_pt == 48.0 || size_pt == 72.0 => {
                &self.dude_raster_24
            }
            CutStyle::Raster => &self.dude_raster_32,
        };
        el().key(key)
            .role("img")
            .label("The Dude")
            .size(size_pt, size_pt)
            .pixels_fit(img.pixels(), SurfaceFit::Fit)
            .image_filter(style.filter())
    }

    /// Build a Rune element displaying the `Day trip` sun-in-shades mark.
    pub fn day_trip_el(&self, key: &'static str, size_pt: f32) -> El {
        el().key(key)
            .role("img")
            .label("Dabaoski Day trip mark")
            .size(size_pt, size_pt)
            .pixels_fit(self.day_trip_mark.pixels(), SurfaceFit::Fit)
    }
}

/// Full pre-warmed art bundle (Dude, Walter, Donny in League & Raster cuts + all 3 marks)
/// for `dabaoski-microapps`, `dabaoski-omni`, and `dabaoski-workbench`.
#[derive(Clone)]
pub struct DabaoskiArt {
    pub wink: WinkArt,
    pub walter_league: Image,
    pub walter_league_small: Image,
    pub walter_raster_32: Image,
    pub walter_raster_24: Image,
    pub donny_league: Image,
    pub donny_league_small: Image,
    pub donny_raster_32: Image,
    pub donny_raster_24: Image,
    pub counterpart_mark: Image,
    pub spare_mark: Image,
}

impl DabaoskiArt {
    pub fn load_warm(waker: rune::Waker) -> Result<Self, ImageError> {
        let wink = WinkArt::load_warm(waker)?;
        let c = &wink.cache;
        let walter_league = decode_svg_sync(c, WALTER_SVG, 288)?;
        let walter_league_small = decode_svg_sync(c, WALTER_SMALL_SVG, 96)?;
        let walter_raster_32 = decode_svg_sync(c, WALTER_RASTER_32_SVG, 32)?;
        let walter_raster_24 = decode_svg_sync(c, WALTER_RASTER_24_SVG, 24)?;
        let donny_league = decode_svg_sync(c, DONNY_SVG, 288)?;
        let donny_league_small = decode_svg_sync(c, DONNY_SMALL_SVG, 96)?;
        let donny_raster_32 = decode_svg_sync(c, DONNY_RASTER_32_SVG, 32)?;
        let donny_raster_24 = decode_svg_sync(c, DONNY_RASTER_24_SVG, 24)?;
        let counterpart_mark = decode_svg_sync(c, COUNTERPART_SVG, 128)?;
        let spare_mark = decode_svg_sync(c, SPARE_SVG, 128)?;
        Ok(Self {
            wink,
            walter_league,
            walter_league_small,
            walter_raster_32,
            walter_raster_24,
            donny_league,
            donny_league_small,
            donny_raster_32,
            donny_raster_24,
            counterpart_mark,
            spare_mark,
        })
    }

    pub fn image_for(&self, persona: Persona, style: CutStyle, size_pt: f32) -> &Image {
        let use_24 = size_pt == 24.0 || size_pt == 48.0 || size_pt == 72.0;
        let small = size_pt <= 40.0;
        match (persona, style) {
            (Persona::Dude, CutStyle::League) => {
                if small {
                    &self.wink.dude_league_small
                } else {
                    &self.wink.dude_league
                }
            }
            (Persona::Dude, CutStyle::Raster) => {
                if use_24 {
                    &self.wink.dude_raster_24
                } else {
                    &self.wink.dude_raster_32
                }
            }
            (Persona::Walter, CutStyle::League) => {
                if small {
                    &self.walter_league_small
                } else {
                    &self.walter_league
                }
            }
            (Persona::Walter, CutStyle::Raster) => {
                if use_24 {
                    &self.walter_raster_24
                } else {
                    &self.walter_raster_32
                }
            }
            (Persona::Donny, CutStyle::League) => {
                if small {
                    &self.donny_league_small
                } else {
                    &self.donny_league
                }
            }
            (Persona::Donny, CutStyle::Raster) => {
                if use_24 {
                    &self.donny_raster_24
                } else {
                    &self.donny_raster_32
                }
            }
        }
    }

    pub fn persona_el(
        &self,
        key: &'static str,
        persona: Persona,
        style: CutStyle,
        size_pt: f32,
    ) -> El {
        let img = self.image_for(persona, style, size_pt);
        el().key(key)
            .role("img")
            .label(persona.label())
            .size(size_pt, size_pt)
            .pixels_fit(img.pixels(), SurfaceFit::Fit)
            .image_filter(style.filter())
    }

    pub fn counterpart_el(&self, key: &'static str, size_pt: f32) -> El {
        el().key(key)
            .role("img")
            .label("Dabaoski Counterpart mark")
            .size(size_pt, size_pt)
            .pixels_fit(self.counterpart_mark.pixels(), SurfaceFit::Fit)
    }

    pub fn spare_el(&self, key: &'static str, size_pt: f32) -> El {
        el().key(key)
            .role("img")
            .label("Dabaoski Spare mark")
            .size(size_pt, size_pt)
            .pixels_fit(self.spare_mark.pixels(), SurfaceFit::Fit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_embedded_svgs_decode_synchronously_to_exact_dimensions() {
        let waker: rune::Waker = Arc::new(|| {});
        let art = DabaoskiArt::load_warm(waker).expect("all embedded SVGs must decode cleanly");

        assert_eq!(art.wink.dude_league.size(), Some([288, 288]));
        assert_eq!(art.wink.dude_league_small.size(), Some([96, 96]));
        assert_eq!(art.wink.dude_raster_32.size(), Some([32, 32]));
        assert_eq!(art.wink.dude_raster_24.size(), Some([24, 24]));

        assert_eq!(art.walter_league.size(), Some([288, 288]));
        assert_eq!(art.walter_raster_32.size(), Some([32, 32]));
        assert_eq!(art.walter_raster_24.size(), Some([24, 24]));

        assert_eq!(art.donny_league.size(), Some([288, 288]));
        assert_eq!(art.donny_raster_32.size(), Some([32, 32]));
        assert_eq!(art.donny_raster_24.size(), Some([24, 24]));

        assert_eq!(art.wink.day_trip_mark.size(), Some([128, 128]));
        assert_eq!(art.counterpart_mark.size(), Some([128, 128]));
        assert_eq!(art.spare_mark.size(), Some([128, 128]));
    }
}
