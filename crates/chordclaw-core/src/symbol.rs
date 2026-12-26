use crate::notes::{accidental_text, write_accidentals};
use std::fmt;

use serde::Serialize;

use crate::ChordClawError;
use crate::formula::{
    ChordFormula, reject_enharmonic_chord_tone_bass, reject_redundant_formula,
    reject_redundant_root_bass,
};
use crate::inline_vec::InlineVec;
use crate::notes::NoteName;
use crate::parse::{normalize_chart_glyphs, parse_descriptor, parse_note_prefix, split_bass};

pub(crate) const MAX_ADDS: usize = 4;
pub(crate) const MAX_ALTERATIONS: usize = 8;
pub(crate) const MAX_OMISSIONS: usize = 4;

#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize)]
pub enum Quality {
    Major,
    Minor,
    Diminished,
    Augmented,
    Sus2,
    Sus4,
    Power,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize)]
pub enum Seventh {
    None,
    Minor,
    Major,
    Diminished,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize)]
pub enum Extension {
    Ninth,
    Eleventh,
    Thirteenth,
}

#[derive(Copy, Clone, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Serialize)]
pub struct Alteration {
    pub(crate) degree: u8,
    pub(crate) accidental: i8,
}

impl Alteration {
    pub fn new(degree: u8, accidental: i8) -> Result<Self, ChordClawError> {
        if !matches!(degree, 5 | 9 | 11 | 13) {
            return Err(ChordClawError::new(format!(
                "invalid alteration degree '{degree}'"
            )));
        }
        if !is_supported_alteration(degree, accidental) {
            return Err(ChordClawError::new(format!(
                "unsupported alteration '{}{}'",
                accidental_text(accidental),
                degree
            )));
        }
        Ok(Self { degree, accidental })
    }

    pub const fn degree(self) -> u8 {
        self.degree
    }

    pub const fn accidental(self) -> i8 {
        self.accidental
    }
}

pub(crate) const fn is_supported_alteration(degree: u8, accidental: i8) -> bool {
    matches!(
        (degree, accidental),
        (5, -1) | (5, 1) | (9, -1) | (9, 1) | (11, 1) | (13, -1)
    )
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize)]
pub struct ChordSpec {
    pub(crate) quality: Quality,
    pub(crate) seventh: Seventh,
    pub(crate) extension: Option<Extension>,
    pub(crate) sixth: bool,
    pub(crate) alt: bool,
    pub(crate) adds: InlineVec<u8, MAX_ADDS>,
    pub(crate) alterations: InlineVec<Alteration, MAX_ALTERATIONS>,
    pub(crate) omissions: InlineVec<u8, MAX_OMISSIONS>,
}

impl Default for ChordSpec {
    fn default() -> Self {
        Self {
            quality: Quality::Major,
            seventh: Seventh::None,
            extension: None,
            sixth: false,
            alt: false,
            adds: InlineVec::default(),
            alterations: InlineVec::default(),
            omissions: InlineVec::default(),
        }
    }
}

impl ChordSpec {
    pub const fn quality(&self) -> Quality {
        self.quality
    }

    pub const fn seventh(&self) -> Seventh {
        self.seventh
    }

    pub const fn extension(&self) -> Option<Extension> {
        self.extension
    }

    pub const fn sixth(&self) -> bool {
        self.sixth
    }

    pub const fn alt(&self) -> bool {
        self.alt
    }

    pub fn adds(&self) -> &[u8] {
        &self.adds
    }

    pub fn alterations(&self) -> &[Alteration] {
        &self.alterations
    }

    pub fn omissions(&self) -> &[u8] {
        &self.omissions
    }

    pub fn suffix(&self) -> String {
        let mut out = String::new();
        let _ = self.write_suffix(&mut out);
        out
    }

    pub(crate) fn suffix_len(&self) -> usize {
        struct Length(usize);
        impl fmt::Write for Length {
            fn write_str(&mut self, s: &str) -> fmt::Result {
                self.0 += s.len();
                Ok(())
            }
        }
        let mut len = Length(0);
        let _ = self.write_suffix(&mut len);
        len.0
    }

    fn write_suffix(&self, out: &mut impl fmt::Write) -> fmt::Result {
        if self.quality == Quality::Power {
            return out.write_str("5");
        }
        if self.alt {
            out.write_str("alt")?;
        } else {
            out.write_str(match self.quality {
                Quality::Minor => "m",
                Quality::Diminished => "dim",
                Quality::Augmented => "aug",
                _ => "",
            })?;
            if self.sixth {
                out.write_str(if self.adds.contains(&9) { "6/9" } else { "6" })?;
            }
            let number = match self.extension {
                Some(Extension::Ninth) => "9",
                Some(Extension::Eleventh) => "11",
                Some(Extension::Thirteenth) => "13",
                None if self.seventh != Seventh::None => "7",
                None => "",
            };
            if self.seventh == Seventh::Major {
                if self.quality == Quality::Minor {
                    write!(out, "(maj{number})")?;
                } else {
                    write!(out, "maj{number}")?;
                }
            } else {
                out.write_str(number)?;
            }
            match self.quality {
                Quality::Sus2 => out.write_str("sus2")?,
                Quality::Sus4 => out.write_str("sus4")?,
                _ => {}
            }
            for add in &self.adds {
                if !self.sixth || *add != 9 {
                    write!(out, "add{add}")?;
                }
            }
            // Keep a leading accidental separate from the root.
            let bare = self.quality == Quality::Major
                && number.is_empty()
                && !self.sixth
                && self.adds.is_empty();
            for (idx, alteration) in self.alterations.iter().enumerate() {
                if bare && idx == 0 {
                    out.write_char('(')?;
                }
                write_accidentals(out, alteration.accidental)?;
                write!(out, "{}", alteration.degree)?;
                if bare && idx == 0 {
                    out.write_char(')')?;
                }
            }
        }
        for omission in &self.omissions {
            write!(out, "no{omission}")?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ChordSymbol {
    pub(crate) root: NoteName,
    pub(crate) spec: ChordSpec,
    pub(crate) bass: Option<NoteName>,
}

impl ChordSymbol {
    pub fn parse(input: &str) -> Result<Self, ChordClawError> {
        let normalized = normalize_chart_glyphs(input);
        let trimmed = normalized.trim();
        if trimmed.is_empty() {
            return Err(ChordClawError::new("empty chord symbol"));
        }

        let (root, rest) = parse_note_prefix(trimmed)?;
        let (descriptor, bass) = split_bass(rest)?;
        let spec = parse_descriptor(descriptor)?;
        let symbol = Self { root, spec, bass };
        symbol.validate()?;
        Ok(symbol)
    }

    pub fn formula(&self) -> ChordFormula {
        ChordFormula::from_parts(self.root, &self.spec)
    }

    fn validate(&self) -> Result<(), ChordClawError> {
        let formula = self.formula();
        reject_redundant_root_bass(self)?;
        reject_enharmonic_chord_tone_bass(self, &formula)?;
        reject_redundant_formula(self, &formula)
    }

    pub const fn root(&self) -> NoteName {
        self.root
    }

    pub const fn bass(&self) -> Option<NoteName> {
        self.bass
    }

    pub const fn spec(&self) -> &ChordSpec {
        &self.spec
    }

    pub fn name(&self) -> String {
        let mut out = format!("{}{}", self.root, self.spec.suffix());
        if let Some(bass) = self.bass {
            out.push('/');
            out.push_str(&bass.to_string());
        }
        out
    }
}
