use std::cmp::Ordering;
use std::fmt::Write as _;

use serde::Serialize;

use crate::ChordClawError;
use crate::candidate_record::{CandidateFormulaSummary, CandidateRecord, CandidateToneSummary};
use crate::formula::{ChordFormula, natural_semitones};
use crate::inline_vec::InlineVec;
use crate::notes::prefer_flat_pitch;
use crate::notes::{
    Fingering, GuitarTuning, NoteName, PitchClass, PitchSet, PlayedFingeringCore, PlayedNote,
    STANDARD_TUNING, play_fingering_core,
};
use crate::symbol::{ChordSpec, MAX_OMISSIONS, Quality, Seventh};

const MAX_IDENTIFY_ANALYSES: usize = 25;

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub enum Confidence {
    Exact,
    Omitted,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, Serialize)]
pub enum AnalysisClass {
    Primary,
    UsefulAlias,
    TheoreticalAlias,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ChordAnalysis {
    pub symbol: String,
    pub root: String,
    pub bass: String,
    pub notes: Vec<String>,
    pub intervals: Vec<String>,
    pub omissions: Vec<String>,
    pub confidence: Confidence,
    pub class: AnalysisClass,
    pub score: u32,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct IdentifyResult {
    pub fingering: String,
    pub notes: Vec<PlayedNote>,
    pub primary: Option<ChordAnalysis>,
    pub aliases: Vec<ChordAnalysis>,
}

pub fn identify(input: &str) -> Result<IdentifyResult, ChordClawError> {
    identify_with_tuning(input, STANDARD_TUNING)
}

pub fn identify_with_tuning(
    input: &str,
    tuning: GuitarTuning,
) -> Result<IdentifyResult, ChordClawError> {
    let fingering = Fingering::parse_with_string_count(input, tuning.string_count())?;
    identify_fingering_with_tuning_ref(&fingering, &tuning)
}

pub fn identify_fingering(fingering: &Fingering) -> Result<IdentifyResult, ChordClawError> {
    identify_fingering_with_tuning_ref(fingering, &STANDARD_TUNING)
}

pub fn identify_fingering_with_tuning(
    fingering: &Fingering,
    tuning: GuitarTuning,
) -> Result<IdentifyResult, ChordClawError> {
    identify_fingering_with_tuning_ref(fingering, &tuning)
}

fn identify_fingering_with_tuning_ref(
    fingering: &Fingering,
    tuning: &GuitarTuning,
) -> Result<IdentifyResult, ChordClawError> {
    if fingering.string_count() != tuning.string_count() {
        return Err(ChordClawError::new(format!(
            "fingering has {} strings but tuning has {}",
            fingering.string_count(),
            tuning.string_count()
        )));
    }

    let played = play_fingering_core(fingering, tuning);
    let core = identify_core(&played, tuning);
    Ok(materialize_identify_result(fingering, &played, core))
}

fn identify_core(
    played: &PlayedFingeringCore,
    tuning: &GuitarTuning,
) -> AnalysisCandidateSet<'static> {
    let Some(bass) = played.bass else {
        return AnalysisCandidateSet::default();
    };
    if played.set.len() < 2 {
        return AnalysisCandidateSet::default();
    }
    let show_chord_tone_bass = tuning.prefers_root_bass();
    let store = candidate_store();
    let mut candidates = AnalysisCandidateSet::default();
    for candidate in store.exact_matches(played.set) {
        candidates.consider(AnalysisCandidate::new(
            candidate,
            bass,
            InlineVec::default(),
            false,
            show_chord_tone_bass,
            false,
        ));
        if !show_chord_tone_bass && bass != candidate.root.pitch_class() {
            candidates.consider(AnalysisCandidate::new(
                candidate,
                bass,
                InlineVec::default(),
                false,
                true,
                false,
            ));
        }
    }

    let played_without_bass = PitchSet {
        bits: played.set.bits & !(1u16 << bass.value()),
    };
    store.for_each_superset_match(played_without_bass, |candidate| {
        if candidate.formula_set.contains(bass) {
            if candidate.formula_set == played.set {
                return;
            }

            let missing = candidate.formula_set.difference(played.set);
            if let Some(omissions) =
                inferred_omission_degrees(missing, candidate.summary, candidate.formula_set)
            {
                candidates.consider(AnalysisCandidate::new(
                    candidate,
                    bass,
                    omissions,
                    true,
                    show_chord_tone_bass,
                    false,
                ));
            }
            return;
        }

        let slash_set = candidate.formula_set.with(bass);
        if played.set == slash_set {
            candidates.consider(AnalysisCandidate::new(
                candidate,
                bass,
                InlineVec::default(),
                false,
                true,
                true,
            ));
            return;
        }

        let missing = candidate.formula_set.difference(played.set);
        if let Some(omissions) =
            inferred_omission_degrees(missing, candidate.summary, candidate.formula_set)
        {
            candidates.consider(AnalysisCandidate::new(
                candidate, bass, omissions, true, true, true,
            ));
        }
    });

    candidates
}

fn materialize_identify_result(
    fingering: &Fingering,
    played: &PlayedFingeringCore,
    candidates: AnalysisCandidateSet<'_>,
) -> IdentifyResult {
    let mut remaining = candidates.iter();
    let first = remaining
        .next()
        .map(|candidate| build_analysis(candidate, None));
    let primary_score = first.as_ref().map_or(0, |a| a.analysis.score);
    let notes = respell_played_notes(
        played.notes.as_slice(),
        first.as_ref().map(|a| &a.spellings),
    );
    let primary = first.map(|built| built.analysis);
    let mut aliases = Vec::with_capacity(candidates.len().saturating_sub(1));
    for candidate in remaining {
        aliases.push(build_analysis(candidate, Some(primary_score)).analysis);
    }

    IdentifyResult {
        fingering: fingering.compact(),
        notes,
        primary,
        aliases,
    }
}

mod generated {
    include!(concat!(env!("OUT_DIR"), "/identify_candidate_data.rs"));
}

struct CandidateStore {
    records: &'static [CandidateRecord],
    exact_offsets: &'static [usize],
    exact_indices: &'static [u16],
    superset_offsets: &'static [usize],
    superset_indices: &'static [u16],
}

impl CandidateStore {
    fn exact_matches(&self, set: PitchSet) -> impl Iterator<Item = &CandidateRecord> {
        let key = usize::from(set.bits);
        self.exact_indices[self.exact_offsets[key]..self.exact_offsets[key + 1]]
            .iter()
            .map(|idx| &self.records[usize::from(*idx)])
    }

    fn for_each_superset_match<'a>(
        &'a self,
        set: PitchSet,
        mut handle: impl FnMut(&'a CandidateRecord),
    ) {
        let key = usize::from(set.bits);
        for idx in
            &self.superset_indices[self.superset_offsets[key]..self.superset_offsets[key + 1]]
        {
            handle(&self.records[usize::from(*idx)]);
        }
    }
}

static CANDIDATE_STORE: CandidateStore = CandidateStore {
    records: &generated::CANDIDATE_RECORDS,
    exact_offsets: &generated::EXACT_OFFSETS,
    exact_indices: &generated::EXACT_INDICES,
    superset_offsets: &generated::SUPERSET_OFFSETS,
    superset_indices: &generated::SUPERSET_INDICES,
};

fn candidate_store() -> &'static CandidateStore {
    &CANDIDATE_STORE
}

#[cfg(test)]
mod generated_candidate_data_tests {
    use super::generated;
    use crate::candidate_data_builder::{build_candidate_indices, build_candidate_records};

    #[test]
    fn complete_chord_families_have_exact_candidates() -> Result<(), crate::ChordClawError> {
        let names = "C Cm C5 Cdim Caug Csus2 Csus4 Cadd9 Cadd11 Cadd13 C6 Cm6 C6/9 Cm6/9
                     C7 Cmaj7 Cm7 Cm(maj7) Cdim7 Cm7b5 C7sus4 C9 Cmaj9 Cm9 C11 Cm11 C13
                     Cmaj13 Calt C7b5#5 C7b9#9 C11b9#9 C13b9#9 Cmaj13#11";
        for name in names.split_whitespace() {
            let symbol = crate::ChordSymbol::parse(name)?;
            let suffix = symbol.spec().suffix();
            assert!(
                super::candidate_store()
                    .exact_matches(symbol.formula().pitch_set())
                    .any(|candidate| candidate.root == symbol.root()
                        && candidate.spec.suffix() == suffix),
                "{name}"
            );
        }
        Ok(())
    }

    #[test]
    fn generated_candidate_data_matches_builder() {
        let records = build_candidate_records();
        let indices = build_candidate_indices(&records);

        assert_eq!(generated::CANDIDATE_RECORDS.as_slice(), records.as_slice());
        assert_eq!(
            generated::EXACT_OFFSETS.as_slice(),
            indices.exact_offsets.as_slice()
        );
        assert_eq!(
            generated::EXACT_INDICES.as_slice(),
            indices
                .exact_indices
                .iter()
                .map(|idx| *idx as u16)
                .collect::<Vec<_>>()
                .as_slice()
        );
        assert_eq!(
            generated::SUPERSET_OFFSETS.as_slice(),
            indices.superset_offsets.as_slice()
        );
        assert_eq!(
            generated::SUPERSET_INDICES.as_slice(),
            indices
                .superset_indices
                .iter()
                .map(|idx| *idx as u16)
                .collect::<Vec<_>>()
                .as_slice()
        );
    }
}

fn respell_played_notes(
    notes: &[PlayedNote],
    spellings: Option<&[Option<NoteName>; 12]>,
) -> Vec<PlayedNote> {
    let Some(spellings) = spellings else {
        return notes.to_vec();
    };

    notes
        .iter()
        .map(|played| {
            let mut respelled = *played;
            if let Some(note) = spellings[usize::from(played.pitch_class)] {
                respelled.note = note;
            }
            respelled
        })
        .collect()
}

pub(crate) fn inferred_omission_degrees(
    missing: PitchSet,
    summary: CandidateFormulaSummary,
    formula_set: PitchSet,
) -> Option<InlineVec<InferredOmission, MAX_OMISSIONS>> {
    if missing.is_empty() {
        return Some(InlineVec::default());
    }

    let mut omissions = InlineVec::<InferredOmission, MAX_OMISSIONS>::default();
    for pitch in missing.iter() {
        let tone = summary.tone_for_pitch(pitch)?;
        if !can_infer_omission(tone, summary) {
            return None;
        }
        if summary.has_degree_not_in(tone.degree, missing) {
            return None;
        }
        omissions.insert_sorted_unique(InferredOmission::from_degree(tone.degree)?);
    }

    if omissions.is_empty() {
        return None;
    }

    if formula_set.difference(missing).len() < 2 {
        return None;
    }

    Some(omissions)
}

#[derive(Copy, Clone, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum InferredOmission {
    Root,
    Third,
    #[default]
    Fifth,
}

impl InferredOmission {
    const fn from_degree(degree: u8) -> Option<Self> {
        match degree {
            1 => Some(Self::Root),
            3 => Some(Self::Third),
            5 => Some(Self::Fifth),
            _ => None,
        }
    }

    pub(crate) const fn degree(self) -> u8 {
        match self {
            Self::Root => 1,
            Self::Third => 3,
            Self::Fifth => 5,
        }
    }
}

pub(crate) fn can_infer_omission(
    tone: CandidateToneSummary,
    summary: CandidateFormulaSummary,
) -> bool {
    match tone.degree {
        1 => summary.tone_count >= 4,
        3 => summary.tone_count >= 4 && summary.has_degree(7),
        5 => tone.is_natural_fifth(),
        _ => false,
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct BuiltAnalysis {
    analysis: ChordAnalysis,
    spellings: [Option<NoteName>; 12],
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct AnalysisCandidate<'a> {
    root: NoteName,
    spec: &'a ChordSpec,
    summary: CandidateFormulaSummary,
    bass: PitchClass,
    omissions: InlineVec<InferredOmission, MAX_OMISSIONS>,
    omitted: bool,
    show_chord_tone_bass: bool,
    slash_bass: bool,
    score: u32,
}

impl<'a> AnalysisCandidate<'a> {
    fn new(
        record: &'a CandidateRecord,
        bass: PitchClass,
        omissions: InlineVec<InferredOmission, MAX_OMISSIONS>,
        omitted: bool,
        show_chord_tone_bass: bool,
        slash_bass: bool,
    ) -> Self {
        let root = record.root;
        let spec = &record.spec;
        let summary = record.summary;
        let mut score = analysis_score(root, spec, summary, bass, &omissions, show_chord_tone_bass);
        for omission in &omissions {
            score += omission_score(*omission, summary);
        }
        score = score.saturating_sub(rooted_extension_omitted_fifth_bonus(
            summary, omitted, &omissions, slash_bass,
        ));
        score = score.saturating_sub(rooted_seventh_omitted_third_bonus(
            root, bass, summary, omitted, &omissions,
        ));
        score = score.saturating_sub(contextual_omission_adjustment(summary, &omissions));

        if slash_bass {
            let interval = slash_bass_interval(root, bass);
            let only_fifth_omitted = omissions.as_slice() == [InferredOmission::Fifth];
            score = match (interval, omitted, only_fifth_omitted) {
                (_, false, _) => score
                    .saturating_sub(exact_slash_bass_offset(spec))
                    .saturating_add(exact_slash_bass_penalty(interval)),
                (2, true, true) => score.saturating_sub(520),
                (1 | 3 | 6 | 8, true, true) => score.saturating_sub(400),
                (5, true, _) => score.saturating_add(220),
                _ => score.saturating_add(260),
            };
        }

        Self {
            root,
            spec,
            summary,
            bass,
            omissions,
            omitted,
            show_chord_tone_bass,
            slash_bass,
            score,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct AnalysisCandidateSet<'a> {
    items: [Option<AnalysisCandidate<'a>>; MAX_IDENTIFY_ANALYSES],
    len: usize,
}

impl Default for AnalysisCandidateSet<'_> {
    fn default() -> Self {
        Self {
            items: std::array::from_fn(|_| None),
            len: 0,
        }
    }
}

impl<'a> AnalysisCandidateSet<'a> {
    fn consider(&mut self, candidate: AnalysisCandidate<'a>) {
        for idx in 0..self.len {
            if let Some(existing) = self.items[idx].as_ref()
                && same_analysis_symbol(existing, &candidate)
            {
                if compare_analysis_candidates(&candidate, existing).is_lt() {
                    self.remove(idx);
                    self.insert_sorted(candidate);
                }
                return;
            }
        }

        if self.len == MAX_IDENTIFY_ANALYSES {
            let Some(worst) = self.items[self.len - 1].as_ref() else {
                return;
            };
            if !compare_analysis_candidates(&candidate, worst).is_lt() {
                return;
            }
            self.len -= 1;
            self.items[self.len] = None;
        }

        self.insert_sorted(candidate);
    }

    fn insert_sorted(&mut self, candidate: AnalysisCandidate<'a>) {
        debug_assert!(self.len < MAX_IDENTIFY_ANALYSES);
        let pos = self.insertion_index(&candidate);
        for idx in (pos..self.len).rev() {
            self.items[idx + 1] = self.items[idx].take();
        }
        self.items[pos] = Some(candidate);
        self.len += 1;
    }

    fn insertion_index(&self, candidate: &AnalysisCandidate<'_>) -> usize {
        let mut pos = 0;
        while pos < self.len {
            let Some(existing) = self.items[pos].as_ref() else {
                break;
            };
            if compare_analysis_candidates(candidate, existing).is_lt() {
                break;
            }
            pos += 1;
        }
        pos
    }

    fn remove(&mut self, pos: usize) {
        debug_assert!(pos < self.len);
        for idx in pos..self.len - 1 {
            self.items[idx] = self.items[idx + 1].take();
        }
        self.len -= 1;
        self.items[self.len] = None;
    }

    fn iter(&self) -> impl Iterator<Item = &AnalysisCandidate<'a>> + '_ {
        self.items.iter().take(self.len).filter_map(Option::as_ref)
    }

    const fn len(&self) -> usize {
        self.len
    }
}

fn compare_analysis_candidates(
    left: &AnalysisCandidate<'_>,
    right: &AnalysisCandidate<'_>,
) -> Ordering {
    left.score
        .cmp(&right.score)
        .then_with(|| compare_symbol_key(left, right))
}

fn compare_symbol_key(left: &AnalysisCandidate<'_>, right: &AnalysisCandidate<'_>) -> Ordering {
    left.root
        .cmp(&right.root)
        .then_with(|| left.spec.cmp(right.spec))
        .then(left.bass.value().cmp(&right.bass.value()))
        .then(left.omissions.as_slice().cmp(right.omissions.as_slice()))
        .then(left.omitted.cmp(&right.omitted))
        .then(left.show_chord_tone_bass.cmp(&right.show_chord_tone_bass))
        .then(left.slash_bass.cmp(&right.slash_bass))
}

fn same_analysis_symbol(left: &AnalysisCandidate<'_>, right: &AnalysisCandidate<'_>) -> bool {
    left.root == right.root
        && left.spec == right.spec
        && same_visible_omissions(&left.omissions, &right.omissions)
        && visible_bass(left) == visible_bass(right)
}

fn same_visible_omissions(
    left: &InlineVec<InferredOmission, MAX_OMISSIONS>,
    right: &InlineVec<InferredOmission, MAX_OMISSIONS>,
) -> bool {
    left.iter()
        .filter(|omission| **omission != InferredOmission::Fifth)
        .eq(right
            .iter()
            .filter(|omission| **omission != InferredOmission::Fifth))
}

fn visible_bass(candidate: &AnalysisCandidate<'_>) -> Option<PitchClass> {
    if candidate.bass != candidate.root.pitch_class() && candidate.show_chord_tone_bass {
        Some(candidate.bass)
    } else {
        None
    }
}

fn build_analysis(candidate: &AnalysisCandidate<'_>, primary_score: Option<u32>) -> BuiltAnalysis {
    let formula = ChordFormula::from_parts(candidate.root, candidate.spec);
    let bass_name = formula
        .tone_for_pitch(candidate.bass)
        .map(|tone| tone.note)
        .unwrap_or_else(|| slash_bass_name(candidate.root, candidate.bass));
    let mut spellings = [None::<NoteName>; 12];
    for tone in &formula.tones {
        spellings[usize::from(tone.pitch_class)] = Some(tone.note);
    }
    spellings[usize::from(candidate.bass.value())] = Some(bass_name);

    let mut symbol = format!("{}{}", candidate.root, candidate.spec.suffix());
    if !candidate.omissions.is_empty() {
        for omission in candidate
            .omissions
            .iter()
            .filter(|omission| **omission != InferredOmission::Fifth)
        {
            symbol.push_str("no");
            let _ = write!(&mut symbol, "{}", omission.degree());
        }
    }
    if candidate.bass != candidate.root.pitch_class() && candidate.show_chord_tone_bass {
        symbol.push('/');
        let _ = write!(&mut symbol, "{bass_name}");
    }

    BuiltAnalysis {
        analysis: ChordAnalysis {
            symbol,
            root: candidate.root.to_string(),
            bass: bass_name.to_string(),
            notes: formula
                .tones
                .iter()
                .map(|tone| tone.note.to_string())
                .collect(),
            intervals: formula
                .tones
                .iter()
                .map(|tone| tone.interval.to_string())
                .collect(),
            omissions: omission_strings(&candidate.omissions),
            confidence: if candidate.omitted {
                Confidence::Omitted
            } else {
                Confidence::Exact
            },
            class: primary_score.map_or(AnalysisClass::Primary, |score| {
                classify_alias(candidate, bass_name, score)
            }),
            score: candidate.score,
        },
        spellings,
    }
}

pub(crate) fn omission_strings(
    omissions: &InlineVec<InferredOmission, MAX_OMISSIONS>,
) -> Vec<String> {
    omissions
        .iter()
        .map(|omission| omission.degree().to_string())
        .collect()
}

fn slash_bass_name(root: NoteName, bass: PitchClass) -> NoteName {
    // `slash_bass_interval` is mod 12, so the interval is always 0..=11; the
    // final arm covers 10|11 and is the only value reachable for a `_` input.
    let steps = match slash_bass_interval(root, bass) {
        0 => 0,
        1 | 2 => 1,
        3 | 4 => 2,
        5 => 3,
        6 | 7 => 4,
        8 | 9 => 5,
        _ => 6,
    };
    let note = NoteName::spell_for_pitch(root.letter.advance(steps), bass);
    if !is_edge_spelling(note) {
        note
    } else {
        NoteName::simple_for_pitch(bass, prefer_flat_pitch(bass))
    }
}

fn exact_slash_bass_penalty(interval: u8) -> u32 {
    match interval {
        1 | 3 | 6 | 8 => 18,
        9..=11 => 120,
        2 | 5 | 7 => 10,
        _ => 30,
    }
}

fn exact_slash_bass_offset(spec: &ChordSpec) -> u32 {
    if matches!(spec.quality, Quality::Major | Quality::Minor)
        && spec.seventh == Seventh::None
        && spec.extension.is_none()
        && !spec.sixth
        && !spec.alt
        && spec.adds.is_empty()
        && spec.alterations.is_empty()
    {
        400
    } else {
        340
    }
}

fn slash_bass_interval(root: NoteName, bass: PitchClass) -> u8 {
    (bass.value() + 12 - root.pitch_class().value()) % 12
}

fn classify_alias(
    candidate: &AnalysisCandidate<'_>,
    bass: NoteName,
    primary_score: u32,
) -> AnalysisClass {
    if candidate.score > primary_score.saturating_add(180) {
        return AnalysisClass::TheoreticalAlias;
    }

    if is_edge_spelling(candidate.root)
        || (visible_bass(candidate).is_some() && is_edge_spelling(bass))
    {
        return AnalysisClass::TheoreticalAlias;
    }

    if candidate.omitted {
        return if candidate.omissions.as_slice() == [InferredOmission::Fifth]
            || contextual_omission_adjustment(candidate.summary, &candidate.omissions) > 0
            || is_rootless_shell(candidate.summary, &candidate.omissions)
        {
            AnalysisClass::UsefulAlias
        } else {
            AnalysisClass::TheoreticalAlias
        };
    }

    let summary = candidate.summary;
    if summary.tone_count <= 4
        && summary
            .degree_by_pitch
            .iter()
            .enumerate()
            .all(|(idx, &degree)| {
                !matches!(degree, 9 | 11 | 13)
                    || i16::from(summary.semitone_by_pitch[idx]) == natural_semitones(degree)
            })
    {
        AnalysisClass::UsefulAlias
    } else {
        AnalysisClass::TheoreticalAlias
    }
}

fn is_edge_spelling(note: NoteName) -> bool {
    note.accidental.unsigned_abs() > 1
        || (note.accidental != 0
            && NoteName::simple_for_pitch(note.pitch_class(), false).accidental == 0)
}

fn omission_score(omission: InferredOmission, summary: CandidateFormulaSummary) -> u32 {
    match omission {
        InferredOmission::Root => {
            if summary_supports_rootless_upper_alias(summary) {
                100
            } else {
                500
            }
        }
        InferredOmission::Third => {
            if summary.tone_count == 4 && summary.has_interval(7, -1) {
                420
            } else {
                500
            }
        }
        InferredOmission::Fifth => {
            if summary.has_upper_structure() {
                40
            } else {
                80
            }
        }
    }
}

fn rooted_extension_omitted_fifth_bonus(
    summary: CandidateFormulaSummary,
    omitted: bool,
    omissions: &[InferredOmission],
    slash_bass: bool,
) -> u32 {
    if !slash_bass
        && omitted
        && omissions == [InferredOmission::Fifth]
        && summary.has_degree(3)
        && summary.has_degree(7)
        && (summary.has_degree(9) || summary.has_degree(13))
        && !summary_has_altered_fifth(summary)
    {
        160
    } else {
        0
    }
}

fn rooted_seventh_omitted_third_bonus(
    root: NoteName,
    bass: PitchClass,
    summary: CandidateFormulaSummary,
    omitted: bool,
    omissions: &[InferredOmission],
) -> u32 {
    if omitted
        && bass == root.pitch_class()
        && omissions == [InferredOmission::Third]
        && summary.has_degree(7)
        && !summary_has_altered_fifth(summary)
    {
        180
    } else {
        0
    }
}

fn analysis_score(
    root: NoteName,
    spec: &ChordSpec,
    summary: CandidateFormulaSummary,
    bass: PitchClass,
    omissions: &[InferredOmission],
    penalize_chord_tone_bass: bool,
) -> u32 {
    let omitted = !omissions.is_empty();
    let mut score = 0u32;
    if bass != root.pitch_class() && penalize_chord_tone_bass {
        // With only the root missing, a complete upper structure still has a functional bass.
        let rootless = omissions == [InferredOmission::Root]
            && is_contextual_rootless_upper_alias(summary, omissions);
        score += if omitted && !rootless {
            400
        } else {
            chord_tone_bass_penalty_from_summary(summary, bass).unwrap_or(400)
        };
    }
    score += u32::try_from(spec.suffix_len()).unwrap_or(100);
    score += u32::from(root.accidental.unsigned_abs()) * 8;
    score += root_spelling_penalty(root);
    score += u32::from(summary.tone_count) * 4;

    if omitted {
        score += 80;
    }
    if spec.extension.is_some() {
        score += 30;
    }
    if !spec.adds.is_empty() {
        score += 20;
    }
    if !spec.alterations.is_empty() {
        score += u32::try_from(spec.alterations.len()).unwrap_or(10) * 25;
    }
    if !omitted
        && spec.seventh == Seventh::None
        && spec.extension.is_none()
        && !spec.adds.is_empty()
        && !spec.adds.contains(&13)
        && spec.alterations.is_empty()
    {
        score = score.saturating_sub(35);
    }
    if matches!(spec.quality, Quality::Major)
        && spec.seventh == Seventh::None
        && spec.extension.is_none()
    {
        score = score.saturating_sub(10);
    }
    if !omitted
        && bass == root.pitch_class()
        && matches!(spec.quality, Quality::Major)
        && matches!(spec.seventh, Seventh::Minor)
        && (spec.extension.is_some() || !spec.alterations.is_empty() || spec.alt)
    {
        score = score.saturating_sub(40);
    }
    score
}

fn contextual_omission_adjustment(
    summary: CandidateFormulaSummary,
    omissions: &[InferredOmission],
) -> u32 {
    if is_contextual_altered_upper_alias(summary, omissions) {
        650
    } else if is_contextual_rootless_half_diminished_alias(summary, omissions) {
        500
    } else if is_contextual_rootless_diminished_seventh_alias(summary, omissions) {
        420
    } else if is_contextual_rootless_upper_alias(summary, omissions) {
        if omissions.contains(&InferredOmission::Fifth) {
            220
        } else {
            100
        }
    } else {
        0
    }
}

fn is_contextual_rootless_upper_alias(
    summary: CandidateFormulaSummary,
    omissions: &[InferredOmission],
) -> bool {
    omissions.contains(&InferredOmission::Root)
        && omissions
            .iter()
            .all(|omission| matches!(*omission, InferredOmission::Root | InferredOmission::Fifth))
        && usize::from(summary.tone_count).saturating_sub(omissions.len()) >= 4
        && !summary_has_altered_fifth(summary)
        && summary_supports_rootless_upper_alias(summary)
}

fn is_contextual_altered_upper_alias(
    summary: CandidateFormulaSummary,
    omissions: &[InferredOmission],
) -> bool {
    omissions.contains(&InferredOmission::Root)
        && omissions.contains(&InferredOmission::Third)
        && omissions
            .iter()
            .all(|omission| matches!(*omission, InferredOmission::Root | InferredOmission::Third))
        && summary.has_interval(7, -1)
        && summary.has_interval(9, -1)
        && summary.has_interval(9, 1)
        && summary.has_interval(13, -1)
}

fn is_contextual_rootless_diminished_seventh_alias(
    summary: CandidateFormulaSummary,
    omissions: &[InferredOmission],
) -> bool {
    omissions == [InferredOmission::Root]
        && summary.has_interval(3, -1)
        && summary.has_interval(5, -1)
        && summary.has_interval(7, -2)
}

fn is_contextual_rootless_half_diminished_alias(
    summary: CandidateFormulaSummary,
    omissions: &[InferredOmission],
) -> bool {
    omissions == [InferredOmission::Root]
        && summary.tone_count == 4
        && summary.has_interval(3, -1)
        && summary.has_interval(5, -1)
        && summary.has_interval(7, -1)
}

fn summary_supports_rootless_upper_alias(summary: CandidateFormulaSummary) -> bool {
    summary.has_upper_structure()
        && summary.has_degree(3)
        && (summary.has_interval(7, -1) || summary.has_interval(7, 0))
}

fn summary_has_altered_fifth(summary: CandidateFormulaSummary) -> bool {
    for pitch in 0..12 {
        if summary.degree_by_pitch[pitch] == 5
            && i16::from(summary.semitone_by_pitch[pitch]) != natural_semitones(5)
        {
            return true;
        }
    }
    false
}

fn is_rootless_shell(summary: CandidateFormulaSummary, omissions: &[InferredOmission]) -> bool {
    omissions == [InferredOmission::Root, InferredOmission::Fifth]
        && summary.has_interval(7, -1)
        && ((summary.has_interval(3, 0) && summary.has_interval(9, 0))
            || summary.has_interval(9, -1)
            || summary.has_interval(9, 1)
            || summary.has_interval(11, 1)
            || summary.has_interval(13, -1))
}

fn chord_tone_bass_penalty_from_summary(
    summary: CandidateFormulaSummary,
    bass: PitchClass,
) -> Option<u32> {
    let tone = summary.tone_for_pitch(bass)?;
    Some(chord_tone_bass_penalty(summary, tone))
}

fn chord_tone_bass_penalty(summary: CandidateFormulaSummary, tone: CandidateToneSummary) -> u32 {
    match tone.degree {
        1 => 0,
        3 => 45,
        5 => 35,
        7 => 70,
        9 | 11 | 13 if has_complete_seventh_core(summary) => 30,
        2 | 4 | 6 | 9 | 11 | 13 => 90,
        _ => 120,
    }
}

fn has_complete_seventh_core(summary: CandidateFormulaSummary) -> bool {
    summary.has_degree(3) && summary.has_interval(5, 0) && summary.has_degree(7)
}

fn root_spelling_penalty(root: NoteName) -> u32 {
    let pitch = root.pitch_class();
    if prefer_flat_pitch(pitch) && root.accidental > 0 {
        return 30;
    }
    if !prefer_flat_pitch(pitch) && root.accidental < 0 {
        return 30;
    }
    0
}
