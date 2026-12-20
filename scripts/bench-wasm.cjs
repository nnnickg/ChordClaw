const assert = require("node:assert/strict");
const { performance } = require("node:perf_hooks");
const {
  chordclaw_identify: identify,
  chordclaw_voicings: voicings,
} = require("../target/wasm-bench/chordclaw_wasm.js");

// The hosted Linux x64 runner took ~3x the local arm64 time in the
// equivalent native workloads. Keep a separate, tighter multiplier there.
const linuxX64 = process.platform === "linux" && process.arch === "x64";
const failures = [];

function bench(run, request, iterations, baselineUs, linuxUs) {
  const input = JSON.stringify(request);
  const response = JSON.parse(run(input));
  assert.equal(response.ok, true, response.error);
  if (run === identify) assert.equal(response.result.primary.symbol, "C/G");
  else assert.ok(response.voicings.length > 0);
  assert.deepEqual(JSON.parse(run(JSON.stringify(response.query))), response);

  const warmUntil = performance.now() + 250;
  while (performance.now() < warmUntil) run(input);
  const samples = [];
  for (let batch = 0; batch < 5; batch++) {
    const start = performance.now();
    for (let i = 0; i < iterations; i++) run(input);
    samples.push((performance.now() - start) * 1000 / iterations);
  }
  const median = samples.sort((a, b) => a - b)[2];
  const budget = linuxX64 ? linuxUs * 2 : baselineUs * 4;
  console.log(`${input} ${median.toFixed(1)} µs/op (budget ${budget} µs)`);
  if (median > budget) failures.push(input);
}

bench(identify, { fingering: "332010" }, 100, 70, 325);
bench(voicings, { chord: "Cmaj7" }, 20, 350, 1050);
bench(voicings, { chord: "C13b9#9", instrument: "guitar7" }, 20, 150, 450);
bench(voicings, { chord: "Cmaj13#11", instrument: "guitar8", maxSpan: 5 }, 5, 7500, 22500);
assert.equal(failures.length, 0, `WASM regressions for ${failures.join(", ")}`);
