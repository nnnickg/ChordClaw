#![allow(clippy::expect_used, clippy::panic)]

use std::hint::black_box;
use std::time::{Duration, Instant};

use chordclaw_core::{
    GuitarTuning, Instrument, VoicingMode, VoicingOptions, analyze_symbol, identify, voicings,
    voicings_with_tuning,
};

fn main() {
    bench_cold("identify_cold_engine", Duration::from_millis(20), || {
        black_box(identify(black_box("332010")).expect("cold identify 332010"));
    });

    bench("analyze_symbol", 5_000, Duration::from_micros(1), || {
        black_box(analyze_symbol(black_box("C13b9#9")).expect("analyze C13b9#9"));
    });

    bench("identify", 1_000, Duration::from_micros(28), || {
        black_box(identify(black_box("332010")).expect("identify 332010"));
    });

    bench("common_voicings", 100, Duration::from_micros(165), || {
        black_box(voicings(black_box("Cmaj7"), VoicingOptions::default()).expect("voicings Cmaj7"));
    });

    bench(
        "wide_curated_voicings",
        2,
        Duration::from_micros(6500),
        || {
            black_box(
                voicings(
                    black_box("Calt"),
                    VoicingOptions {
                        min_fret: 0,
                        max_fret: 24,
                        max_span: 24,
                        mode: VoicingMode::Curated { limit: 1000 },
                    },
                )
                .expect("wide curated Calt"),
            );
        },
    );

    bench("worst_allowed_all", 3, Duration::from_micros(4200), || {
        black_box(
            voicings(
                black_box("C7"),
                VoicingOptions {
                    min_fret: 0,
                    max_fret: 18,
                    max_span: 6,
                    mode: VoicingMode::All,
                },
            )
            .expect("bounded --all C7"),
        );
    });

    let dadgad = GuitarTuning::parse("DADGAD").expect("DADGAD tuning");
    bench(
        "alternate_tuning_voicings",
        100,
        Duration::from_micros(85),
        || {
            black_box(
                voicings_with_tuning(black_box("Dsus4"), dadgad, VoicingOptions::default())
                    .expect("DADGAD Dsus4 voicings"),
            );
        },
    );

    let ukulele = Instrument::Ukulele.default_tuning();
    bench("ukulele_voicings", 500, Duration::from_micros(10), || {
        black_box(
            voicings_with_tuning(black_box("C"), ukulele, VoicingOptions::default())
                .expect("ukulele C voicings"),
        );
    });

    for (name, instrument, chord, baseline_us) in [
        ("guitar7_voicings", Instrument::Guitar7, "C13b9#9", 200),
        ("guitar8_voicings", Instrument::Guitar8, "Cmaj13#11", 3500),
    ] {
        let tuning = instrument.default_tuning();
        bench(name, 5, Duration::from_micros(baseline_us), || {
            let shapes = voicings_with_tuning(black_box(chord), tuning, VoicingOptions::default())
                .expect("extended range voicings");
            assert!(!black_box(shapes).is_empty());
        });
    }
}

fn bench(name: &str, iterations: u32, baseline: Duration, mut run: impl FnMut()) {
    run();
    let mut samples = [Duration::ZERO; 5];
    for sample in &mut samples {
        let started = Instant::now();
        for _ in 0..iterations {
            run();
        }
        *sample = started.elapsed() / iterations;
    }
    samples.sort_unstable();
    let median = samples[2];
    // Local release baselines. Allow for slower and shared CI runners.
    let budget = baseline * 4;
    println!("{name}: {median:?}/op (baseline {baseline:?}, budget {budget:?})");
    assert!(
        median <= budget,
        "{name} exceeded benchmark contract: {median:?} > {budget:?}"
    );
}

fn bench_cold(name: &str, max_total: Duration, mut run: impl FnMut()) {
    let started = Instant::now();
    run();
    let elapsed = started.elapsed();
    println!("{name}: {elapsed:?} first call");
    assert!(
        elapsed <= max_total,
        "{name} exceeded benchmark contract: {elapsed:?} > {max_total:?}"
    );
}
