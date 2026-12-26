mod shared;
pub use shared::*;

#[cfg(test)]
mod candidate_data_builder;
mod candidate_record;
mod formula;
mod identify;
mod inline_vec;
mod notes;
mod parse;
mod scoring;
mod symbol;
mod voicing;

pub use formula::{ChordFormula, ChordTone, IntervalName, analyze_symbol};
pub use identify::{
    AnalysisClass, ChordAnalysis, Confidence, IdentifyResult, identify, identify_fingering,
    identify_fingering_with_tuning, identify_with_tuning,
};
pub use notes::{
    Fingering, GuitarTuning, Instrument, NoteLetter, NoteName, PitchClass, PlayedNote,
    STANDARD_7_STRING_TUNING, STANDARD_7_STRING_TUNING_NOTES, STANDARD_8_STRING_TUNING,
    STANDARD_8_STRING_TUNING_NOTES, STANDARD_TUNING, STANDARD_TUNING_NOTES,
    STANDARD_UKULELE_TUNING, STANDARD_UKULELE_TUNING_NOTES, Tuning, UKULELE_TUNING, UkuleleTuning,
};
pub use scoring::VoicingScoreBreakdown;
pub use symbol::{Alteration, ChordSpec, ChordSymbol, Extension, Quality, Seventh};
pub use voicing::{
    Voicing, VoicingMode, VoicingOptions, VoicingScoreContext, voicing_score_breakdown_with_tuning,
    voicings, voicings_with_tuning,
};

#[cfg(test)]
mod tests;
