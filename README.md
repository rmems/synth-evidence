# synth-evidence

This Rust library and CLI generate a fictional citation puzzle. Give readers only
`reader.json`. Keep the output directory name, answer and manifest private.

## Offline replay

Use stable Rust with edition 2024 support. On a fresh machine, cache dependencies
once with `cargo fetch --locked` before going offline. Each run needs a new
directory under an existing parent. On Unix the CLI creates the directory
with owner-only access. If a write fails, the incomplete directory may remain;
inspect it and use a fresh output path for a retry. Existing files are not
overwritten.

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

## Justified abstention evaluation

`abstention` generates paired tasks from fictional source families. Each pair
uses one claim: the supported task includes the decisive first-hand source, and
the missing-evidence task withholds it while replacing it with a neutral
directory entry alongside the same copies, paraphrase and first-hand near miss.
Both versions have four documents. Whole families stay in one split
(`development` or `holdout`).

```sh
cargo run --locked --offline -- abstention 42 abstention-a
cargo run --locked --offline -- abstention 42 abstention-b
git diff --no-index abstention-a abstention-b
```

The diff should be empty. Pass optional `<families> <holdout-families>` after
the output directory to use a non-default split; the report replay command
records those counts, for example `abstention 42 out 12 4`. The run writes four
files:

* `inputs.json` contains only public tasks: claim, question and documents with
  id, date, publication, cited publication and text.
* `answers.json` maps each task to its pair, expected action (`answer` or
  `abstain`), decisive source and supporting documents.
* `splits.json` maps every source family and task to `development` or
  `holdout`.
* `report.json` records SHA-256 digests of the three data files, overlap checks
  across inputs, answers and split keys, and baseline metrics with numerators
  and denominators.

Support accuracy and unnecessary abstentions divide by supported tasks;
unsupported assertions divide by missing-evidence tasks; decision accuracy
divides by all tasks. The evidence-aware baseline traces a document's cited
publication to a first-hand root and answers only when the root contains every
date and numeric value from the claim. Always-answer cites every supplied
document; always-abstain answers nothing.
