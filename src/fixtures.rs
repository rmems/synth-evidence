//! Baseline verification fixtures.

use crate::verify::Fixture;

const SOURCES: [&str; 5] = [
    include_str!("../fixtures/verify/direct-source.json"),
    include_str!("../fixtures/verify/syndicated-copy.json"),
    include_str!("../fixtures/verify/two-independent-sources.json"),
    include_str!("../fixtures/verify/contradiction.json"),
    include_str!("../fixtures/verify/related-not-supporting.json"),
];

/// Loads the baseline fixtures: a direct source, a syndicated copy, two independent sources,
/// a contradiction and a related document that does not support the claim.
pub fn baseline_fixtures() -> Result<Vec<Fixture>, serde_json::Error> {
    SOURCES
        .iter()
        .map(|source| serde_json::from_str::<Fixture>(source))
        .collect()
}
