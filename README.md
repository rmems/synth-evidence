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

## Verify claim support

`src/verify.rs` scores answers against released evidence and a separate source
ledger. The ledger assigns document IDs, citation edges and the verbatim passages
that support or contradict the claim. Documents are matched by publication and
date; dates must be valid ISO-8601 calendar dates, every ledger passage must
occur in the released text, and a copy may not cite a later document.

Citation chains resolve through the document graph, so repeated claims trace back
to one origin. Only distinct origins count as observations: reordering citations
or citing duplicate copies never increases support. An answer must cite every
origin behind its verdict and report the full observation count. A citation is
rejected when its passage is not a registered support for the verdict, even if
the document ID is valid.

The five fixtures under `fixtures/verify` cover a direct source, a syndicated copy,
two independent sources, a contradiction and a related document that does not
support the claim. Compare the provenance-aware verifier with a naive
citation-count scorer, which reports claim accuracy and source-count error
separately:

```sh
cargo run --locked --offline -- report
```
