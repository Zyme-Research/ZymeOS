//! The `"gallery"` area ([309]): how much detail Gallery draws its room
//! with, as Gallery's own menu writes it (Quality ▸, since [529]) and
//! `zyme-gallery` follows it. No Settings page sets it.
//!
//! ```json
//! "gallery": { "quality": "low" }
//! ```
//!
//! `quality` is `"auto"`, `"high"`, `"medium"` or `"low"`. Nothing saved (no
//! area, no field, or a word that's none of the four) is Auto, and Auto is
//! saved as nothing, so a later change of what Auto means reaches everyone
//! who never chose.
//!
//! **Auto** picks a level from the graphics adapter: [`auto`], a plain rule
//! over three facts ([`Adapter`]: what kind of device, whether it was reached
//! through OpenGL, and its name), with no GPU type in it, so Gallery (which
//! asks its own adapter) needs nothing of wgpu here, and it is tested with
//! stand-ins.
//!
//! What each level bundles (anti-aliasing, the full-size copy, texture
//! filtering, the render scale) is Gallery's own (`zyme-gallery`'s
//! `quality`); this is only the choice and Auto's rule. An area that
//! belongs to one app rather than to the session, kept in the session's
//! store because Gallery already kept it here (`apps/settings.md` §2).

use serde::{Deserialize, Serialize};

use crate::Settings;

/// The area's name in `settings.json`.
pub const AREA: &str = "gallery";

/// What the person chose.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Quality {
    /// A level picked from the graphics adapter ([`auto`]): the default.
    #[default]
    Auto,
    High,
    Medium,
    Low,
}

impl Quality {
    /// The four, in the page's order.
    pub const ALL: [Quality; 4] = [Quality::Auto, Quality::High, Quality::Medium, Quality::Low];

    /// As stored, and as `zyme-gallery --quality` takes it.
    pub fn name(self) -> &'static str {
        match self {
            Quality::Auto => "auto",
            Quality::High => "high",
            Quality::Medium => "medium",
            Quality::Low => "low",
        }
    }

    /// The choice of that name, if it is one.
    pub fn named(name: &str) -> Option<Quality> {
        Quality::ALL.into_iter().find(|quality| quality.name() == name)
    }

    /// The level this choice draws at: its own, or for Auto the one
    /// [`auto`] picks for `adapter`.
    pub fn level(self, adapter: &Adapter<'_>) -> Level {
        match self {
            Quality::Auto => auto(adapter),
            Quality::High => Level::High,
            Quality::Medium => Level::Medium,
            Quality::Low => Level::Low,
        }
    }
}

/// A level Gallery draws at: what a choice comes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    High,
    Medium,
    Low,
}

impl Level {
    /// As the page and Gallery say it.
    pub fn label(self) -> &'static str {
        match self {
            Level::High => "High",
            Level::Medium => "Medium",
            Level::Low => "Low",
        }
    }
}

/// What kind of device an adapter is, as the graphics layer reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A graphics card of its own.
    Discrete,
    /// Graphics built into the processor.
    Integrated,
    /// A virtual machine's.
    Virtual,
    /// No GPU: drawn on the processor (llvmpipe, lavapipe).
    Software,
    /// Not reported.
    Unknown,
}

/// The facts about an adapter Auto's rule reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Adapter<'a> {
    pub kind: Kind,
    /// Reached through OpenGL rather than Vulkan (or Metal, or DirectX).
    pub gl: bool,
    /// Its name as the driver gives it.
    pub name: &'a str,
}

/// Names a software rasteriser goes by, lower case: an OpenGL driver doesn't
/// always say it's one.
const SOFTWARE: [&str; 5] = ["llvmpipe", "lavapipe", "softpipe", "swrast", "swiftshader"];

/// A VM's pass-through renderer, lower case: its name carries the host's
/// card ("virgl (NVIDIA …)"), which would otherwise read as a card of its
/// own.
const PASSED_THROUGH: [&str; 2] = ["virgl", "venus"];

/// The level Auto picks, the first that fits:
///
/// 1. software rendering (its kind, or a rasteriser's name): **Low**;
/// 2. a virtual machine's GPU (its kind, or virgl's name): **Medium**;
/// 3. a graphics card of its own: **High**;
/// 4. integrated graphics: **Medium**;
/// 5. unknown, through OpenGL: **Low** (OpenGL is where Gallery lands when
///    there's no Vulkan, and a device even it can't name is taken for weak);
/// 6. unknown otherwise: **Medium**.
///
/// Untuned ([309]): the rule was written before any weak machine was
/// measured (`apps/gallery.md` §6), so it errs low.
pub fn auto(adapter: &Adapter<'_>) -> Level {
    let name = adapter.name.to_lowercase();
    let named = |names: &[&str]| names.iter().any(|known| name.contains(known));
    if adapter.kind == Kind::Software || named(&SOFTWARE) {
        return Level::Low;
    }
    if adapter.kind == Kind::Virtual || named(&PASSED_THROUGH) {
        return Level::Medium;
    }
    match adapter.kind {
        Kind::Discrete => Level::High,
        Kind::Unknown if adapter.gl => Level::Low,
        _ => Level::Medium,
    }
}

/// The area as stored.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Gallery {
    quality: Quality,
}

/// The choice `settings` hold: Auto until one is saved.
pub fn quality(settings: &Settings) -> Quality {
    settings.area::<Gallery>(AREA).quality
}

/// Saves the choice. Auto takes the field out (and an area left empty goes
/// too), so nothing saved is Auto.
pub fn set_quality(settings: &mut Settings, quality: Quality) {
    if quality == Quality::Auto {
        settings.remove(AREA, "quality");
    } else {
        settings.set(AREA, "quality", quality.name().into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn from(value: serde_json::Value) -> Quality {
        let settings = Settings::from_json(json!({ "gallery": value }).to_string().as_bytes()).expect("json");
        quality(&settings)
    }

    #[test]
    fn nothing_saved_is_auto() {
        assert_eq!(quality(&Settings::default()), Quality::Auto, "no area");
        assert_eq!(from(json!({})), Quality::Auto, "no field");
        assert_eq!(from(json!({ "quality": "ultra" })), Quality::Auto, "not a level");
        assert_eq!(from(json!({ "quality": 3 })), Quality::Auto, "not a word");
        assert_eq!(from(json!("low")), Quality::Auto, "not a section");
    }

    #[test]
    fn each_choice_round_trips_and_auto_saves_as_nothing() {
        let mut settings = Settings::default();
        for choice in [Quality::High, Quality::Medium, Quality::Low] {
            set_quality(&mut settings, choice);
            assert_eq!(settings.get(AREA, "quality"), Some(&json!(choice.name())));
            assert_eq!(quality(&settings), choice);
            assert_eq!(Quality::named(choice.name()), Some(choice));
        }
        settings.set(AREA, "later", json!(1));
        set_quality(&mut settings, Quality::Auto);
        assert_eq!(settings.get(AREA, "quality"), None, "Auto is the field gone");
        assert_eq!(settings.get(AREA, "later"), Some(&json!(1)), "a field this version doesn't know is kept");
        assert_eq!(quality(&settings), Quality::Auto);
        settings.remove(AREA, "later");
        assert!(!settings.areas().contains_key(AREA), "an area left empty goes");
        assert_eq!(Quality::named("auto"), Some(Quality::Auto));
        assert_eq!(Quality::named("High"), None, "lower case only");
    }

    fn adapter(kind: Kind, gl: bool, name: &str) -> Adapter<'_> {
        Adapter { kind, gl, name }
    }

    #[test]
    fn auto_picks_from_the_adapter() {
        for (kind, gl, name, level) in [
            // Cards of their own.
            (Kind::Discrete, false, "NVIDIA GeForce RTX 3090 Ti", Level::High),
            (Kind::Discrete, true, "NVIDIA GeForce RTX 3090 Ti/PCIe/SSE2", Level::High),
            (Kind::Discrete, false, "AMD Radeon RX 6600 (RADV NAVI23)", Level::High),
            // Integrated: the Surface Laptop 3's, a Raspberry Pi's.
            (Kind::Integrated, false, "Intel(R) Iris(R) Plus Graphics (ICL GT2)", Level::Medium),
            (Kind::Integrated, true, "Mesa Intel(R) UHD Graphics 620 (KBL GT2)", Level::Medium),
            (Kind::Integrated, false, "V3D 4.2.14.0", Level::Medium),
            // Software, by kind or by name alone.
            (Kind::Software, false, "llvmpipe (LLVM 19.1.7, 256 bits)", Level::Low),
            (Kind::Unknown, true, "llvmpipe (LLVM 19.1.7, 256 bits)", Level::Low),
            (Kind::Integrated, true, "softpipe", Level::Low),
            (Kind::Software, false, "SwiftShader Device (Subzero)", Level::Low),
            // A VM: virgl names the host's card, and is still the VM's.
            (Kind::Virtual, false, "Virtio-GPU Venus (NVIDIA GeForce RTX 3090 Ti)", Level::Medium),
            (Kind::Discrete, true, "virgl (NVIDIA GeForce RTX 3090 Ti/PCIe/SSE2)", Level::Medium),
            (Kind::Unknown, true, "virgl (Mesa Intel(R) Iris(R) Plus Graphics)", Level::Medium),
            (Kind::Virtual, true, "SVGA3D; build: RELEASE; LLVM;", Level::Medium),
            // Nothing known.
            (Kind::Unknown, true, "Some GL Renderer", Level::Low),
            (Kind::Unknown, false, "Some Device", Level::Medium),
        ] {
            assert_eq!(auto(&adapter(kind, gl, name)), level, "{kind:?}, gl {gl}, {name}");
        }
    }

    #[test]
    fn a_chosen_level_ignores_the_adapter() {
        let weak = adapter(Kind::Software, true, "llvmpipe");
        let strong = adapter(Kind::Discrete, false, "NVIDIA GeForce RTX 3090 Ti");
        assert_eq!(Quality::High.level(&weak), Level::High);
        assert_eq!(Quality::Low.level(&strong), Level::Low);
        assert_eq!(Quality::Medium.level(&strong), Level::Medium);
        assert_eq!(Quality::Auto.level(&weak), Level::Low);
        assert_eq!(Quality::Auto.level(&strong), Level::High);
    }
}
