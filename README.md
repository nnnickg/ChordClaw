<p align="center">
  <img src=".github/assets/thbb10.png" width="360" alt="">
</p>

<h1 align="center"><img src=".github/assets/chordclaw.png" width="40" height="40" align="middle" alt=""> ChordClaw</h1>

<p align="center">
  <strong>What chord am I playing?</strong><br>
  ChordClaw is a command-line chord finder for guitar and ukulele on macOS and Linux.<br>
  Enter fret positions to identify a chord, or a chord name to see voicings and diagrams.
</p>

<p align="center">
  <a href="https://github.com/nnnickg/ChordClaw/releases/latest/download/chordclaw-darwin-arm64.tar.gz"><img src=".github/assets/download-macos.svg" width="206" alt="Download for macOS · Apple Silicon"></a>
  &nbsp;
  <a href="https://github.com/nnnickg/ChordClaw/releases/latest/download/chordclaw-linux-x86_64.tar.gz"><img src=".github/assets/download-linux.svg" width="206" alt="Download for Linux · x86_64"></a>
</p>

<p align="center">
  <code>022000</code> → <strong>Em</strong> &nbsp; · &nbsp;
  <code>2010</code> → <strong>F</strong> &nbsp; · &nbsp;
  <a href="https://github.com/nnnickg/ChordClaw/releases/latest">Latest release and checksums</a>
</p>

## Getting started

Download the archive for your system, extract it and open a terminal in the
extracted folder. Try an open E minor chord on guitar.

```console
$ ./chordclaw identify 022000
Input: 022000
Notes: E B E G B E
Primary: Em
```

Enter one fret per string, from low E to high E on standard guitar or
G to A on ukulele. Use `0` for an open string and `x` for a muted string.
Separate frets with dashes for double digits, as in `10-x-11-9-8-x`.

Move the `chordclaw` binary into a directory on your `PATH` to run it from anywhere.

## Find a chord or a fingering

| What you want | Command |
| --- | --- |
| Name a ukulele chord | `chordclaw identify 2010` |
| Draw a guitar fingering | `chordclaw identify --diagram x32010` |
| Find three ways to play Em | `chordclaw voicings --limit 3 Em` |
| Find C shapes on frets 12–15 | `chordclaw voicings --min-fret 12 --max-fret 15 C` |
| Find ukulele voicings for Am | `chordclaw voicings --instrument ukulele Am` |
| See the notes and intervals | `chordclaw analyze 'C7#9#11'` |

ChordClaw calculates voicings from intervals and tuning. Several chord names
can fit the same notes. Use `--explain` to see how ChordClaw ranks them.

<details>
<summary>Instruments and alternate tunings</summary>

`identify` counts strings to infer the instrument unless you supply
`--instrument` or `--tuning`. `voicings` defaults to six-string guitar.

| Strings | Instrument | Standard tuning |
| --- | --- | --- |
| 4 | `ukulele` | `GCEA` (high G) |
| 6 | `guitar` | `EADGBE` |
| 7 | `guitar7` | `BEADGBE` |
| 8 | `guitar8` | `F#BEADGBE` |

```sh
chordclaw identify --instrument guitar7 0000000
chordclaw identify --tuning DADGAD 000000
chordclaw identify --tuning 'F#BEADGBE' 00000000
chordclaw voicings --tuning D,A,D,G,A,D Dsus4
chordclaw voicings --tuning G3,C4,E4,A4 Am
```

Write tuning notes together or separate them with commas. If you specify
octaves, include one for every string. Use uppercase `B` for the note B in
compact tuning strings. Lowercase `b` after a note means flat.
Transposing high-G `GCEA` preserves its re-entrant string order, except that
baritone `DGBE` defaults to low D.
Use explicit octaves for low-G ukulele, high-D baritone or custom tunings.

</details>

<details>
<summary>Search limits, diagrams and JSON</summary>

```sh
chordclaw identify --json x12010
chordclaw identify --explain x12010
chordclaw voicings --diagram --limit 3 C
chordclaw voicings --explain --max-fret 15 --limit 5 C13b9
chordclaw voicings --all --max-span 3 C
```

- `--min-fret`, `--max-fret` and `--max-span` accept values from 0 to 30.
  A positive minimum excludes open strings. A minimum of 12 or higher searches
  through fret 30 unless you set a maximum.
- `--limit` returns up to 1,000 curated voicings. `--all` allows up to 25,000
  generated voicings. Narrow the fret range or span for larger searches.
- `--explain` shows ranked chord candidates or voicing score components.
  `--diagram` draws ASCII diagrams in text mode. Use `--json` for scripts.
- `alt` uses the intervals `1 3 b7 b9 #9 b13`. Use `no1` or `no3` to omit the
  root or third, as in `Caltno1no3`.

</details>

## Building from source

From the repository root, install the CLI with Cargo or build a standalone
binary in `target/release/`. The workspace crates are unpublished on crates.io.

```sh
cargo install --locked --path crates/chordclaw-cli
```

<details>
<summary>Local build and development checks</summary>

```sh
cargo build --release --locked -p chordclaw-cli
./target/release/chordclaw identify 022000

cargo fmt --all --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo llvm-cov -p chordclaw-core --lib --locked --summary-only --fail-under-lines 90
cargo bench -p chordclaw-core --bench perf --locked
cargo deny check
```

The WASM benchmark runs the compiled bindings in Node.js and checks query replay.

```sh
rustup target add wasm32-unknown-unknown
cargo install --locked wasm-bindgen-cli --version "$(scripts/chordclaw-version.sh wasm-bindgen)"
scripts/bench-wasm.sh
```

</details>

See the [engine notes](docs/engine.md) for the chord grammar, ranking rules
and voicing search.

## License

[MIT](LICENSE-MIT) · [Notice](NOTICE.md)
