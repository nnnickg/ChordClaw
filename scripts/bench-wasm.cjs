const assert = require("node:assert/strict");
const { performance } = require("node:perf_hooks");
const {
  chordclaw_identify: identify,
  chordclaw_voicings: voicings,
} = require("../target/wasm-bench/chordclaw_wasm.js");

function bench(run, request, iterations, baselineUs) {
  const input = JSON.stringify(request);
  const response = JSON.parse(run(input));
  assert.equal(response.ok, true, response.error);
  if (run === identify) assert.equal(response.result.primary.symbol, "C/G");
  else assert.ok(response.voicings.length > 0);
  assert.deepEqual(JSON.parse(run(JSON.stringify(response.query))), response);

  const samples = [];
  for (let batch = 0; batch < 6; batch++) {
    const start = performance.now();
    for (let i = 0; i < iterations; i++) run(input);
    if (batch > 0) samples.push((performance.now() - start) * 1000 / iterations);
  }
  const median = samples.sort((a, b) => a - b)[2];
  console.log(`${input} ${median.toFixed(1)} µs/op (baseline ${baselineUs} µs)`);
  assert.ok(median <= baselineUs * 4, `WASM regression for ${input}`);
}

bench(identify, { fingering: "332010" }, 100, 70);
bench(voicings, { chord: "Cmaj7" }, 20, 350);
bench(voicings, { chord: "C13b9#9", instrument: "guitar7" }, 20, 150);
bench(voicings, { chord: "Cmaj13#11", instrument: "guitar8", maxSpan: 5 }, 5, 7500);
