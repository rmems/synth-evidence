# synth-evidence

This Rust library and CLI generate a fictional citation puzzle. Give readers only
`reader.json`. Keep the output directory name, answer and manifest private.

## Offline replay

Use stable Rust with edition 2024 support. On a fresh machine, cache dependencies
once with `cargo fetch --locked` before going offline. Each run needs a new
directory under an existing parent. On Unix the CLI creates the directory
with owner-only access. A failed file write triggers cleanup so the same
output path can be retried.

```sh
cargo run --locked --offline -- copies 42 packet-a
cargo run --locked --offline -- copies 42 packet-b
git diff --no-index packet-a packet-b
cargo run --locked --offline -- independent 42 packet-c
cargo fmt --check
cargo clippy --locked --offline --all-targets -- -D warnings
cargo test --locked --offline
```

The diff should be empty. The CLI test repeats both scenarios with seed 43,
compares all three files byte for byte and recomputes both SHA-256 digests.

## Dated corrections and retractions

The correction fixture replays an amended fictional measurement of the Lake Nera
meteor. Each document records when the observation happened (`observed_on`) and
when the text became available to readers (`available_on`). A view includes only
documents whose `available_on` is on or before its cutoff, so a correction
published nine days after the observation cannot leak into an earlier view. The
original document stays in the later view; corrections and retractions name the
assertions they supersede, and copies repeat an assertion without activating it.
A copy of an outdated document therefore cannot restore a superseded or retracted
claim.

Replay a before and after pair around the correction and around the retraction:

```sh
cargo run --locked --offline -- correction 2031-04-20 2031-04-21 replay-correction
cargo run --locked --offline -- correction 2031-04-24 2031-04-26 replay-retraction
```

Each command writes `before/` and `after/` directories, each with
`reader.json`, `answer.json` and `manifest.json`. Give it a new directory;
existing output is never overwritten.

### Tie rule

Documents available on the cutoff date are included and applied in this order:
ascending `available_on`, then kind (observation, copy, correction, retraction),
then ascending document ID. References must resolve to a document or assertion applied earlier in this order; forward references are rejected before replay. A correction replaces the assertion it supersedes and
a retraction withdraws its target; copies never create a new active assertion.
When active assertions for one claim conflict, the newest `available_on` wins and
ties break on ascending assertion ID. The answer key records every conflict and
its candidate assertions, and `selected` reports `null` when no active assertion
remains for a claim.

## How to read the evidence

All three documents support the same timed meteor sighting. Count distinct
firsthand records, even when two cameras observe the same event. In this
fixture a named publication and date identify a citation. A station describing
its own camera supplies a firsthand record.

* In `copies`, North Shore quotes Valley Sky, which names the Larch Point
  bulletin. Both reports trace back to the ridge camera, giving one observation.
* In `independent`, the April 14 document instead reports North Shore's pier
  camera record. That adds a second observation.

## File contract

* `reader.json` contains the claim, question and dated publications with text.
* `answer.json` pairs document IDs with reader order by position. The roots map
  traces each ID to its originating document. The observation count is the
  number of distinct roots. The library rejects duplicate IDs, missing targets
  and cycles before scoring.
* `manifest.json` records schema version 1, scenario, unsigned 64-bit seed and
  SHA-256 hashes of the exact reader and answer bytes. JSON uses UTF-8, fixed
  field order, sorted map keys, two-space indentation and a final LF.
  The seed selects one of six document permutations by rotation and reversal.
  It changes presentation only.
* As-of packets use manifest schema version 2 with `kind: "asof"`, `role`
  (`before` or `after`), `cutoff` and SHA-256 hashes of `reader.json` and
  `answer.json`. Their reader contains only documents available by the cutoff,
  with `observed_on`, `available_on`, `kind`, assertions, copies and
  `supersedes` links. Their answer lists visible document IDs in application
  order, each assertion's status (`active`, `superseded`, `retracted`) and
  the document that resolved it, the selected value per claim and any conflicts.
