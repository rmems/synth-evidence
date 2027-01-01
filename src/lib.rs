pub mod asof;

pub use asof::{AsOfError, PairedBundle, correction_corpus, correction_pair, replay_as_of};

use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Scenario {
    Copies,
    Independent,
}

#[derive(Debug, PartialEq, Eq)]
pub enum GraphError {
    Duplicate(String),
    Dangling(String),
    Cycle(String),
}

/// Each document either reports an observation or cites one earlier source.
/// Return the originating document for every ID, including the origins themselves.
pub fn resolve_sources(
    edges: &[(&str, Option<&str>)],
) -> Result<BTreeMap<String, String>, GraphError> {
    let mut links = BTreeMap::new();
    for &(id, parent) in edges {
        if links.insert(id, parent).is_some() {
            return Err(GraphError::Duplicate(id.into()));
        }
    }
    let mut roots = BTreeMap::<String, String>::new();
    for &start in links.keys() {
        let mut path = BTreeSet::new();
        let mut current = start;
        let root = loop {
            if let Some(known) = roots.get(current) {
                break known.clone();
            }
            if !path.insert(current) {
                return Err(GraphError::Cycle(current.into()));
            }
            match links.get(current) {
                Some(Some(next)) => current = next,
                Some(None) => break current.to_owned(),
                None => return Err(GraphError::Dangling(current.into())),
            }
        };
        for id in path {
            roots.insert(id.to_owned(), root.clone());
        }
    }
    Ok(roots)
}

#[derive(Serialize)]
struct Document {
    date: &'static str,
    publication: &'static str,
    text: &'static str,
}

struct Record {
    id: &'static str,
    cites: Option<&'static str>,
    document: Document,
}

#[derive(Serialize)]
struct Packet {
    claim: &'static str,
    question: &'static str,
    documents: Vec<Document>,
}

#[derive(Serialize)]
struct Answer {
    observations: usize,
    // Aligned with the reader's document order.
    document_ids: Vec<&'static str>,
    roots: BTreeMap<String, String>,
}

#[derive(Serialize)]
struct Manifest {
    schema_version: u32,
    seed: u64,
    scenario: Scenario,
    sha256: BTreeMap<&'static str, String>,
}

pub struct Bundle {
    pub reader: Vec<u8>,
    pub answer: Vec<u8>,
    pub manifest: Vec<u8>,
}

pub fn generate(scenario: Scenario, seed: u64) -> Result<Bundle, GraphError> {
    let mut records = [
        Record {
            id: "src-01",
            cites: None,
            document: Document {
                date: "2031-04-12",
                publication: "Larch Point Observatory Bulletin",
                text: "At 21:14 UTC on April 12 our ridge camera recorded a green meteor over Lake Nera.",
            },
        },
        Record {
            id: "src-02",
            cites: Some("src-01"),
            document: Document {
                date: "2031-04-13",
                publication: "Valley Sky Newsletter",
                text: "The April 12 Larch Point Observatory Bulletin reports a green meteor over Lake Nera at 21:14 UTC that evening.",
            },
        },
        match scenario {
            Scenario::Copies => Record {
                id: "src-03",
                cites: Some("src-02"),
                document: Document {
                    date: "2031-04-14",
                    publication: "North Shore Newsletter",
                    text: "From the April 13 Valley Sky Newsletter, quoting Larch Point: a green meteor crossed Lake Nera at 21:14 UTC on April 12.",
                },
            },
            Scenario::Independent => Record {
                id: "src-03",
                cites: None,
                document: Document {
                    date: "2031-04-14",
                    publication: "North Shore Observatory Bulletin",
                    text: "Our pier camera recorded a green meteor over Lake Nera at 21:14 UTC on April 12. We checked the timestamp against our station clock.",
                },
            },
        },
    ];
    records.rotate_left((seed % 3) as usize);
    if seed % 6 >= 3 {
        records.reverse();
    }
    let roots = resolve_sources(&records.each_ref().map(|r| (r.id, r.cites)))?;
    let answer = encode(&Answer {
        observations: roots.values().collect::<BTreeSet<_>>().len(),
        document_ids: records.iter().map(|r| r.id).collect(),
        roots,
    });
    let reader = encode(&Packet {
        claim: "A green meteor appeared over Lake Nera on April 12, 2031 at 21:14 UTC.",
        question: "How many distinct observations support the claim? Trace the citations.",
        documents: records.into_iter().map(|r| r.document).collect(),
    });
    let manifest = encode(&Manifest {
        schema_version: 1,
        seed,
        scenario,
        sha256: BTreeMap::from([
            ("reader.json", format!("{:x}", Sha256::digest(&reader))),
            ("answer.json", format!("{:x}", Sha256::digest(&answer))),
        ]),
    });
    Ok(Bundle {
        reader,
        answer,
        manifest,
    })
}

fn encode(value: &impl Serialize) -> Vec<u8> {
    let mut bytes = serde_json::to_vec_pretty(value).expect("fixed JSON schema with string keys");
    bytes.push(b'\n');
    bytes
}
