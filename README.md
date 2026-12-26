<p align="center">
  <img src=".github/assets/thbb10.png" width="360" alt="">
</p>

<h1 align="center"><sub><img src=".github/assets/chordclaw.png" width="35" height="35" alt=""></sub> ChordClaw</h1>

<p align="center">
  <strong>That sounded good. What did I just play?</strong><br>
  ChordClaw is a command-line chord finder for guitar and ukulele.<br>
  Give it fret positions to name a chord, or a chord name to find fingerings.
</p>

<p align="center">
  <a href="https://github.com/nnnickg/ChordClaw/releases/latest/download/chordclaw-darwin-arm64.tar.gz"><img src=".github/assets/download-macos.svg" width="206" alt="Download for macOS · Apple Silicon"></a>
  &nbsp;
  <a href="https://github.com/nnnickg/ChordClaw/releases/latest/download/chordclaw-linux-x86_64.tar.gz"><img src=".github/assets/download-linux.svg" width="206" alt="Download for Linux · x86_64"></a>
</p>

<p align="center">
  <a href="https://me.nnnickg.com/chordclaw.html">Try it in your browser</a>
  &nbsp; · &nbsp;
  <a href="https://github.com/nnnickg/ChordClaw/releases/latest">Release notes and checksums</a>
</p>

## What's in here

| What you want | Command |
| --- | --- |
| Name a guitar chord | `chordclaw identify 022000` → **Em** |
| Name a ukulele chord | `chordclaw identify 2010` → **F** |
| Draw a guitar fingering | `chordclaw identify --diagram x32010` |
| Find three ways to play Em | `chordclaw voicings --limit 3 Em` |
| Find C shapes on frets 12–15 | `chordclaw voicings --min-fret 12 --max-fret 15 C` |
| Find ukulele voicings for Am | `chordclaw voicings --instrument ukulele Am` |
| See the notes and intervals | `chordclaw analyze 'C7#9#11'` |

For `2010`, ChordClaw also suggests `Csus4add13`. You can probably get away
with calling it **F**. Use `--explain` to see how the names rank.

## Getting started

Download the CLI for **macOS** (Apple Silicon) or **Linux** (x86_64).
Extract the archive, open a terminal in the extracted folder and try an
open E minor chord on guitar.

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

## Tunings and voicings

ChordClaw calculates voicings from intervals and tuning. Try a different
tuning or restrict the search to the frets you can actually reach.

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
  A positive minimum excludes open strings. With a positive minimum, the default
  maximum rises from 12 to 30 if the minimum reaches 12 or the requested
  span would extend past 12. An explicit maximum always wins.
- `--limit` returns up to 1,000 curated voicings. `--all` allows up to 25,000
  generated voicings. Narrow the fret range or span for larger searches.
- `--explain` shows ranked chord candidates or voicing score components.
  `--diagram` draws ASCII diagrams in text mode. Use `--json` for scripts.
- `alt` uses the intervals `1 3 b7 b9 #9 b13`. Use `no1` or `no3` to omit the
  root or third, as in `Caltno1no3`.

</details>

## Building from source

Install the CLI from the repository root. The workspace crates are
unpublished on crates.io.

```sh
cargo install --locked --path crates/chordclaw-cli
chordclaw identify 022000
chordclaw --help
```

<details>
<summary>Development and verification</summary>

Build and test locally without installing the binary.

```sh
cargo build --release --locked -p chordclaw-cli
./target/release/chordclaw identify 022000
cargo test --workspace --locked
```

The [Rust core](crates/chordclaw-core) powers the [CLI](crates/chordclaw-cli)
and the [WebAssembly bindings](crates/chordclaw-wasm) used by the browser demo.

[Contributor checks and benchmarks](CONTRIBUTING.md) ·
[Chord grammar, ranking and voicing search](docs/engine.md)

</details>

## License

[MIT](LICENSE-MIT) covers the source code. See the [notice](NOTICE.md) for
how ChordClaw generates voicings.
