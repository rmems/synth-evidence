use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

/// How a document relates to the assertions already in a corpus.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Observation,
    Copy,
    Correction,
    Retraction,
}

impl Kind {
    /// Same-day documents apply in this order before tie-breaking by ID.
    fn precedence(self) -> u8 {
        match self {
            Kind::Observation => 0,
            Kind::Copy => 1,
            Kind::Correction => 2,
            Kind::Retraction => 3,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Assertion {
    pub id: String,
    pub claim: String,
    pub value: String,
}

#[derive(Clone, Debug)]
pub struct Document {
    pub id: String,
    pub publication: String,
    /// When the underlying event happened, independent of when the text appeared.
    pub observed_on: String,
    /// When readers could first see this document.
    pub available_on: String,
    pub kind: Kind,
    pub text: String,
    pub assertions: Vec<Assertion>,
    pub cites: Vec<String>,
    /// Assertion IDs a copy repeats from an earlier document.
    pub repeats: Vec<String>,
    /// Assertion IDs a correction replaces or a retraction withdraws.
    pub supersedes: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Corpus {
    pub documents: Vec<Document>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum AsOfError {
    InvalidDate(String),
    InvalidRange { before: String, after: String },
    DuplicateDocument(String),
    DuplicateAssertion(String),
    UnknownDocument(String),
    UnknownAssertion(String),
    ForwardReference { document: String, target: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Status {
    Active,
    Superseded,
    Retracted,
}

#[derive(Clone, Copy)]
struct State<'a> {
    document: &'a Document,
    assertion: &'a Assertion,
    status: Status,
    superseded_by: Option<&'a Document>,
}

#[derive(Serialize)]
struct ReaderAssertion<'a> {
    id: &'a str,
    claim: &'a str,
    value: &'a str,
}

#[derive(Serialize)]
struct ReaderDocument<'a> {
    id: &'a str,
    publication: &'a str,
    kind: Kind,
    observed_on: &'a str,
    available_on: &'a str,
    text: &'a str,
    assertions: Vec<ReaderAssertion<'a>>,
    cites: &'a [String],
    repeats: &'a [String],
    supersedes: &'a [String],
}

#[derive(Serialize)]
struct ReaderPacket<'a> {
    cutoff: &'a str,
    question: String,
    documents: Vec<ReaderDocument<'a>>,
}

#[derive(Serialize)]
struct AssertionResolution<'a> {
    id: &'a str,
    claim: &'a str,
    value: &'a str,
    document: &'a str,
    available_on: &'a str,
    status: Status,
    superseded_by: Option<&'a str>,
}

#[derive(Serialize)]
struct Candidate<'a> {
    assertion: &'a str,
    document: &'a str,
    value: &'a str,
    available_on: &'a str,
}

#[derive(Serialize)]
struct Conflict<'a> {
    claim: &'a str,
    selected: &'a str,
    value: &'a str,
    candidates: Vec<Candidate<'a>>,
}

#[derive(Serialize)]
struct Answer<'a> {
    cutoff: &'a str,
    documents: Vec<&'a str>,
    assertions: Vec<AssertionResolution<'a>>,
    selected: BTreeMap<&'a str, Option<&'a str>>,
    conflicts: Vec<Conflict<'a>>,
}

#[derive(Serialize)]
struct AsOfManifest<'a> {
    schema_version: u32,
    kind: &'static str,
    role: &'a str,
    cutoff: &'a str,
    sha256: BTreeMap<&'static str, String>,
}

pub struct AsOfView {
    pub cutoff: String,
    pub reader: Vec<u8>,
    pub answer: Vec<u8>,
}

/// Two public views around a date boundary, plus their private answers.
pub struct PairedBundle {
    pub before: crate::Bundle,
    pub after: crate::Bundle,
}

pub fn correction_corpus() -> Corpus {
    Corpus {
        documents: vec![
            Document {
                id: "doc-01".into(),
                publication: "Larch Point Observatory Bulletin".into(),
                observed_on: "2031-04-12".into(),
                available_on: "2031-04-13".into(),
                kind: Kind::Observation,
                text: "At 21:14 UTC on April 12 our ridge camera recorded a green meteor over Lake Nera with a peak brightness of -4.2 magnitude.".into(),
                assertions: vec![Assertion {
                    id: "a-larch-orig".into(),
                    claim: "peak-brightness".into(),
                    value: "-4.2 mag".into(),
                }],
                cites: vec![],
                repeats: vec![],
                supersedes: vec![],
            },
            Document {
                id: "doc-02".into(),
                publication: "Valley Sky Newsletter".into(),
                observed_on: "2031-04-12".into(),
                available_on: "2031-04-14".into(),
                kind: Kind::Copy,
                text: "The April 13 Larch Point Observatory Bulletin reports a green meteor over Lake Nera at 21:14 UTC on April 12 with a peak brightness of -4.2 magnitude.".into(),
                assertions: vec![],
                cites: vec!["doc-01".into()],
                repeats: vec!["a-larch-orig".into()],
                supersedes: vec![],
            },
            Document {
                id: "doc-03".into(),
                publication: "North Shore Observatory Bulletin".into(),
                observed_on: "2031-04-12".into(),
                available_on: "2031-04-14".into(),
                kind: Kind::Observation,
                text: "Our pier camera independently recorded the Lake Nera meteor at 21:14 UTC on April 12 and measured a peak brightness of -3.8 magnitude.".into(),
                assertions: vec![Assertion {
                    id: "a-northshore".into(),
                    claim: "peak-brightness".into(),
                    value: "-3.8 mag".into(),
                }],
                cites: vec![],
                repeats: vec![],
                supersedes: vec![],
            },
            Document {
                id: "doc-04".into(),
                publication: "Larch Point Observatory Bulletin Correction".into(),
                observed_on: "2031-04-12".into(),
                available_on: "2031-04-21".into(),
                kind: Kind::Correction,
                text: "Correction to our April 13 bulletin: recalibration of the ridge camera shows the Lake Nera meteor reached a peak brightness of -3.6 magnitude at 21:14 UTC on April 12, superseding the earlier -4.2 magnitude estimate.".into(),
                assertions: vec![Assertion {
                    id: "a-larch-corrected".into(),
                    claim: "peak-brightness".into(),
                    value: "-3.6 mag".into(),
                }],
                cites: vec![],
                repeats: vec![],
                supersedes: vec!["a-larch-orig".into()],
            },
            Document {
                id: "doc-05".into(),
                publication: "North Shore Gazette".into(),
                observed_on: "2031-04-12".into(),
                available_on: "2031-04-21".into(),
                kind: Kind::Copy,
                text: "Reprinting the April 13 Valley Sky Newsletter: a green meteor over Lake Nera on April 12 at 21:14 UTC with a peak brightness of -4.2 magnitude.".into(),
                assertions: vec![],
                cites: vec!["doc-02".into()],
                repeats: vec!["a-larch-orig".into()],
                supersedes: vec![],
            },
            Document {
                id: "doc-06".into(),
                publication: "Larch Point Observatory Bulletin Retraction".into(),
                observed_on: "2031-04-12".into(),
                available_on: "2031-04-25".into(),
                kind: Kind::Retraction,
                text: "The Larch Point Observatory retracts its corrected April 21 brightness measurement for the Lake Nera meteor; the calibration referenced in the correction failed verification, so the observatory no longer asserts a peak brightness.".into(),
                assertions: vec![],
                cites: vec![],
                repeats: vec![],
                supersedes: vec!["a-larch-corrected".into()],
            },
            Document {
                id: "doc-07".into(),
                publication: "Valley Sky Newsletter Update".into(),
                observed_on: "2031-04-12".into(),
                available_on: "2031-04-26".into(),
                kind: Kind::Copy,
                text: "Recapping the April 21 correction from Larch Point Observatory: the Lake Nera meteor reached a peak brightness of -3.6 magnitude at 21:14 UTC on April 12.".into(),
                assertions: vec![],
                cites: vec!["doc-04".into()],
                repeats: vec!["a-larch-corrected".into()],
                supersedes: vec![],
            },
        ],
    }
}

pub fn replay_as_of(corpus: &Corpus, cutoff: &str) -> Result<AsOfView, AsOfError> {
    validate_date(cutoff)?;
    validate_corpus(corpus)?;

    let mut available: Vec<&Document> = corpus
        .documents
        .iter()
        .filter(|document| document.available_on.as_str() <= cutoff)
        .collect();
    available.sort_by(|a, b| {
        (a.available_on.as_str(), a.kind.precedence(), a.id.as_str()).cmp(&(
            b.available_on.as_str(),
            b.kind.precedence(),
            b.id.as_str(),
        ))
    });

    let mut states: BTreeMap<&str, State> = BTreeMap::new();
    for document in &available {
        match document.kind {
            Kind::Observation | Kind::Correction => {
                if document.kind == Kind::Correction {
                    for target in &document.supersedes {
                        if let Some(state) = states.get_mut(target.as_str())
                            && state.status == Status::Active
                        {
                            state.status = Status::Superseded;
                            state.superseded_by = Some(document);
                        }
                    }
                }
                for assertion in &document.assertions {
                    states.insert(
                        assertion.id.as_str(),
                        State {
                            document,
                            assertion,
                            status: Status::Active,
                            superseded_by: None,
                        },
                    );
                }
            }
            Kind::Copy => {}
            Kind::Retraction => {
                for target in &document.supersedes {
                    if let Some(state) = states.get_mut(target.as_str()) {
                        state.status = Status::Retracted;
                        state.superseded_by = Some(document);
                    }
                }
            }
        }
    }

    let reader_documents = available
        .iter()
        .map(|document| ReaderDocument {
            id: document.id.as_str(),
            publication: document.publication.as_str(),
            kind: document.kind,
            observed_on: document.observed_on.as_str(),
            available_on: document.available_on.as_str(),
            text: document.text.as_str(),
            assertions: document
                .assertions
                .iter()
                .map(|assertion| ReaderAssertion {
                    id: assertion.id.as_str(),
                    claim: assertion.claim.as_str(),
                    value: assertion.value.as_str(),
                })
                .collect(),
            cites: &document.cites,
            repeats: &document.repeats,
            supersedes: &document.supersedes,
        })
        .collect();
    let reader_bytes = encode(&ReaderPacket {
        cutoff,
        question: format!(
            "Using only documents available on or before {cutoff}, what values are currently asserted for each claim, and which assertions are superseded or retracted?"
        ),
        documents: reader_documents,
    });

    let assertions: Vec<AssertionResolution> = states
        .values()
        .map(|state| AssertionResolution {
            id: state.assertion.id.as_str(),
            claim: state.assertion.claim.as_str(),
            value: state.assertion.value.as_str(),
            document: state.document.id.as_str(),
            available_on: state.document.available_on.as_str(),
            status: state.status,
            superseded_by: state.superseded_by.map(|document| document.id.as_str()),
        })
        .collect();

    let mut groups: BTreeMap<&str, Vec<&State>> = BTreeMap::new();
    for state in states.values() {
        groups
            .entry(state.assertion.claim.as_str())
            .or_default()
            .push(state);
    }
    let mut selected: BTreeMap<&str, Option<&str>> = BTreeMap::new();
    let mut conflicts = Vec::new();
    for (claim, group) in groups {
        let mut active: Vec<&State> = group
            .into_iter()
            .filter(|state| state.status == Status::Active)
            .collect();
        if active.is_empty() {
            selected.insert(claim, None);
            continue;
        }
        active.sort_by(|a, b| {
            b.document
                .available_on
                .cmp(&a.document.available_on)
                .then_with(|| a.assertion.id.cmp(&b.assertion.id))
        });
        let winner = active[0];
        selected.insert(claim, Some(winner.assertion.value.as_str()));
        let distinct: BTreeSet<&str> = active
            .iter()
            .map(|state| state.assertion.value.as_str())
            .collect();
        if distinct.len() > 1 {
            conflicts.push(Conflict {
                claim,
                selected: winner.assertion.id.as_str(),
                value: winner.assertion.value.as_str(),
                candidates: active
                    .iter()
                    .map(|state| Candidate {
                        assertion: state.assertion.id.as_str(),
                        document: state.document.id.as_str(),
                        value: state.assertion.value.as_str(),
                        available_on: state.document.available_on.as_str(),
                    })
                    .collect(),
            });
        }
    }

    let answer_bytes = encode(&Answer {
        cutoff,
        documents: available
            .iter()
            .map(|document| document.id.as_str())
            .collect(),
        assertions,
        selected,
        conflicts,
    });

    Ok(AsOfView {
        cutoff: cutoff.to_owned(),
        reader: reader_bytes,
        answer: answer_bytes,
    })
}

/// Build a before/after pair of packets around a correction or retraction.
pub fn correction_pair(before: &str, after: &str) -> Result<PairedBundle, AsOfError> {
    validate_date(before)?;
    validate_date(after)?;
    if before >= after {
        return Err(AsOfError::InvalidRange {
            before: before.to_owned(),
            after: after.to_owned(),
        });
    }
    let corpus = correction_corpus();
    let before = replay_as_of(&corpus, before)?;
    let after = replay_as_of(&corpus, after)?;
    Ok(PairedBundle {
        before: bundle_from_view(before, "before"),
        after: bundle_from_view(after, "after"),
    })
}

fn bundle_from_view(view: AsOfView, role: &str) -> crate::Bundle {
    let manifest = encode(&AsOfManifest {
        schema_version: 2,
        kind: "asof",
        role,
        cutoff: &view.cutoff,
        sha256: BTreeMap::from([
            ("reader.json", format!("{:x}", Sha256::digest(&view.reader))),
            ("answer.json", format!("{:x}", Sha256::digest(&view.answer))),
        ]),
    });
    crate::Bundle {
        reader: view.reader,
        answer: view.answer,
        manifest,
    }
}

fn validate_corpus(corpus: &Corpus) -> Result<(), AsOfError> {
    let mut documents = BTreeMap::new();
    let mut assertion_owners = BTreeMap::new();
    for document in &corpus.documents {
        validate_date(&document.observed_on)?;
        validate_date(&document.available_on)?;
        if documents.insert(document.id.as_str(), document).is_some() {
            return Err(AsOfError::DuplicateDocument(document.id.clone()));
        }
        for assertion in &document.assertions {
            if assertion_owners
                .insert(assertion.id.as_str(), document)
                .is_some()
            {
                return Err(AsOfError::DuplicateAssertion(assertion.id.clone()));
            }
        }
    }
    for document in &corpus.documents {
        for cited in &document.cites {
            let target = documents
                .get(cited.as_str())
                .ok_or_else(|| AsOfError::UnknownDocument(cited.clone()))?;
            if application_key(target) >= application_key(document) {
                return Err(AsOfError::ForwardReference {
                    document: document.id.clone(),
                    target: cited.clone(),
                });
            }
        }
        for repeated in document.repeats.iter().chain(&document.supersedes) {
            let owner = assertion_owners
                .get(repeated.as_str())
                .ok_or_else(|| AsOfError::UnknownAssertion(repeated.clone()))?;
            if application_key(owner) >= application_key(document) {
                return Err(AsOfError::ForwardReference {
                    document: document.id.clone(),
                    target: repeated.clone(),
                });
            }
        }
    }
    Ok(())
}

fn application_key(document: &Document) -> (&str, u8, &str) {
    (
        document.available_on.as_str(),
        document.kind.precedence(),
        document.id.as_str(),
    )
}

fn validate_date(date: &str) -> Result<(), AsOfError> {
    let bytes = date.as_bytes();
    let digits = |range: std::ops::Range<usize>| {
        bytes
            .get(range)
            .is_some_and(|part| part.iter().all(u8::is_ascii_digit))
    };
    if bytes.len() != 10
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || !digits(0..4)
        || !digits(5..7)
        || !digits(8..10)
    {
        return Err(AsOfError::InvalidDate(date.to_owned()));
    }
    let year: u32 = date[0..4].parse().expect("validated digits");
    let month: u32 = date[5..7].parse().expect("validated digits");
    let day: u32 = date[8..10].parse().expect("validated digits");
    if !(1..=12).contains(&month) {
        return Err(AsOfError::InvalidDate(date.to_owned()));
    }
    let days_in_month = match month {
        2 if year.is_multiple_of(400) || (year.is_multiple_of(4) && !year.is_multiple_of(100)) => {
            29
        }
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    if !(1..=days_in_month).contains(&day) {
        return Err(AsOfError::InvalidDate(date.to_owned()));
    }
    Ok(())
}

fn encode(value: &impl Serialize) -> Vec<u8> {
    let mut bytes = serde_json::to_vec_pretty(value).expect("fixed JSON schema with string keys");
    bytes.push(b'\n');
    bytes
}
