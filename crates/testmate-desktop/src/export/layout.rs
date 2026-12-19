//! Page geometry shared by the Word and PDF writers (PRD Report layout,
//! F14-1, F14-11, P2-4): the paper size, the margins, and which steps get
//! a landscape page.

use testmate_core::report::ReportStep;

use super::Renditions;
use crate::settings::PaperSize;

/// Page margin on every side, in points (about 2 cm), in both formats.
pub(crate) const MARGIN_PT: f32 = 56.0;
/// An image wider than this (width ÷ height) is "wide": its step is laid
/// out on landscape pages (F14-11). A 16:10 screen is 1.6.
pub(crate) const WIDE_ASPECT: f32 = 1.4;

/// A paper size, portrait, in points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Paper {
    pub w: f32,
    pub h: f32,
}

impl Paper {
    pub(crate) const A4: Paper = Paper { w: 595.28, h: 841.89 };
    pub(crate) const LETTER: Paper = Paper { w: 612.0, h: 792.0 };

    /// The paper for a setting: `Auto` follows the locale (BCP 47 or
    /// POSIX: `en-US`, `en_US.UTF-8`).
    pub(crate) fn resolve(setting: PaperSize, locale: &str) -> Paper {
        match setting {
            PaperSize::A4 => Paper::A4,
            PaperSize::Letter => Paper::LETTER,
            PaperSize::Auto if uses_letter(locale) => Paper::LETTER,
            PaperSize::Auto => Paper::A4,
        }
    }

    /// Page width and height in points, turned for landscape.
    pub(crate) fn page(self, landscape: bool) -> (f32, f32) {
        if landscape {
            (self.h, self.w)
        } else {
            (self.w, self.h)
        }
    }
}

/// Points to twentieths of a point (Word page units).
pub(crate) fn twips(pt: f32) -> u32 {
    (pt * 20.0).round() as u32
}

/// Whether the locale's region uses US Letter (CLDR paper-size data).
pub(crate) fn uses_letter(locale: &str) -> bool {
    const LETTER: &[&str] = &[
        "US", "CA", "MX", "PH", "CL", "CO", "VE", "GT", "PR", "CR", "PA", "SV", "NI", "BZ",
    ];
    let base = locale.split(['.', '@']).next().unwrap_or("");
    base.split(['-', '_'])
        .skip(1)
        .find(|p| p.len() == 2 && p.chars().all(|c| c.is_ascii_alphabetic()))
        .is_some_and(|r| LETTER.contains(&r.to_ascii_uppercase().as_str()))
}

/// Whether an image of `w` × `h` pixels is wide.
pub(crate) fn is_wide(w: u32, h: u32) -> bool {
    h > 0 && w as f32 / h as f32 > WIDE_ASPECT
}

/// A step goes on landscape pages when any image it shows is wide.
pub(crate) fn landscape(step: &ReportStep, images: &Renditions) -> bool {
    step.images
        .iter()
        .filter(|i| !i.withheld)
        .filter_map(|i| images.get(&i.evidence_id))
        .any(|r| is_wide(r.width, r.height))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paper_follows_the_locale_when_auto_f14_11() {
        for l in ["en-US", "en_US.UTF-8", "es-MX", "fr-CA", "en-PH", "zh-Hant-US"] {
            assert_eq!(Paper::resolve(PaperSize::Auto, l), Paper::LETTER, "{l}");
        }
        for l in ["en-GB", "en-IN", "de-DE", "ta-IN", "en", "", "C", "fr_FR@euro"] {
            assert_eq!(Paper::resolve(PaperSize::Auto, l), Paper::A4, "{l}");
        }
        assert_eq!(Paper::resolve(PaperSize::A4, "en-US"), Paper::A4);
        assert_eq!(Paper::resolve(PaperSize::Letter, "en-IN"), Paper::LETTER);
        assert_eq!(Paper::A4.page(true), (841.89, 595.28));
        assert_eq!(twips(Paper::A4.w), 11906);
    }

    #[test]
    fn wide_is_wider_than_1_4() {
        assert!(is_wide(2880, 1800));
        assert!(is_wide(5120, 1440));
        assert!(!is_wide(1400, 1000));
        assert!(!is_wide(1440, 3000));
        assert!(!is_wide(10, 0));
    }
}
