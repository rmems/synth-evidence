//! Verify claim support from released evidence and a separate source ledger.

use crate::{GraphError, resolve_sources};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub const LEDGER_SCHEMA_VERSION: u32 = 1;

/// Released evidence shown to the reader.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Evidence {
    pub claim: String,
    pub documents: Vec<EvidenceDocument>,
}

/// One released document. Released documents carry no IDs; the ledger matches them by publication and date.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvidenceDocument {
    pub date: String,
    pub publication: String,
    pub text: String,
}

/// Ground truth kept apart from the released evidence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceLedger {
    pub schema_version: u32,
    pub documents: Vec<LedgerEntry>,
}

/// One ledger record. `copies` names the document this one repeats; `None` marks a firsthand record.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedgerEntry {
    pub id: String,
    pub publication: String,
    pub date: String,
    pub copies: Option<String>,
    #[serde(default)]
    pub supports: Vec<String>,
    #[serde(default)]
    pub contradicts: Vec<String>,
}

/// Claim support judgment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    /// Supporting observations exist and none contradicts the claim.
    Supported,
    /// At least one independent observation contradicts the claim.
    Contradicted,
    /// No document supports or contradicts the claim.
    Unsupported,
}

impl fmt::Display for Verdict {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Verdict::Supported => "supported",
            Verdict::Contradicted => "contradicted",
            Verdict::Unsupported => "unsupported",
        })
    }
}

/// Outcome of reconstructing provenance and claim support from the evidence and ledger.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Assessment {
    pub verdict: Verdict,
    pub supporting_observations: usize,
    pub contradicting_observations: usize,
}

#[derive(Clone, Debug)]
struct VerifiedDocument {
    date: (u16, u8, u8),
    supports: Vec<String>,
    contradicts: Vec<String>,
}

fn parse_date(date: &str) -> Option<(u16, u8, u8)> {
    let bytes = date.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    if bytes
        .iter()
        .enumerate()
        .any(|(index, byte)| index != 4 && index != 7 && !byte.is_ascii_digit())
    {
        return None;
    }
    let year: u16 = date[0..4].parse().ok()?;
    let month: u8 = date[5..7].parse().ok()?;
    let day: u8 = date[8..10].parse().ok()?;
    let leap = (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return None,
    };
    if day == 0 || day > days {
        return None;
    }
    Some((year, month, day))
}

/// A submitted answer to the citation question.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answer {
    pub verdict: Verdict,
    /// Number of independent observations behind the verdict.
    pub observations: usize,
    pub citations: Vec<Citation>,
}

/// A cited document and the passage claimed to justify the verdict.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Citation {
    pub document_id: String,
    pub passage: String,
}

/// Accepted answer with the independent origins recovered from its citations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedAnswer {
    pub verdict: Verdict,
    pub observations: usize,
    pub origins: Vec<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum VerifyError {
    UnsupportedSchema(u32),
    InvalidDate {
        publication: String,
        date: String,
    },
    DuplicateEvidenceDocument {
        publication: String,
        date: String,
    },
    UnmatchedLedgerEntry(String),
    DuplicateLedgerTarget(String),
    UnmatchedEvidenceDocument {
        publication: String,
        date: String,
    },
    MissingPassage {
        document_id: String,
        passage: String,
    },
    ConflictingPassage {
        document_id: String,
    },
    Graph(GraphError),
    NonChronologicalCitation {
        document_id: String,
        cited_id: String,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub enum AnswerError {
    UnknownDocument {
        document_id: String,
    },
    WrongPassage {
        document_id: String,
        passage: String,
    },
    UnexpectedCitations,
    IncorrectVerdict {
        expected: Verdict,
        actual: Verdict,
    },
    IncorrectObservationCount {
        expected: usize,
        actual: usize,
    },
    MissingOrigins {
        origins: Vec<String>,
    },
}

/// Reconstructs provenance from released evidence and a separate source ledger.
#[derive(Debug)]
pub struct Verifier {
    documents: BTreeMap<String, VerifiedDocument>,
    roots: BTreeMap<String, String>,
}

impl Verifier {
    pub fn new(evidence: &Evidence, ledger: &SourceLedger) -> Result<Self, VerifyError> {
        if ledger.schema_version != LEDGER_SCHEMA_VERSION {
            return Err(VerifyError::UnsupportedSchema(ledger.schema_version));
        }
        for (index, document) in evidence.documents.iter().enumerate() {
            if parse_date(&document.date).is_none() {
                return Err(VerifyError::InvalidDate {
                    publication: document.publication.clone(),
                    date: document.date.clone(),
                });
            }
            if evidence.documents[..index].iter().any(|earlier| {
                earlier.publication == document.publication && earlier.date == document.date
            }) {
                return Err(VerifyError::DuplicateEvidenceDocument {
                    publication: document.publication.clone(),
                    date: document.date.clone(),
                });
            }
        }
        let mut matched = BTreeSet::new();
        let mut documents = BTreeMap::new();
        let mut edges = Vec::with_capacity(ledger.documents.len());
        for entry in &ledger.documents {
            let index = evidence
                .documents
                .iter()
                .position(|document| {
                    document.publication == entry.publication && document.date == entry.date
                })
                .ok_or_else(|| VerifyError::UnmatchedLedgerEntry(entry.id.clone()))?;
            if !matched.insert(index) {
                return Err(VerifyError::DuplicateLedgerTarget(entry.id.clone()));
            }
            let document = &evidence.documents[index];
            for passage in entry.supports.iter().chain(&entry.contradicts) {
                if passage.is_empty() || !document.text.contains(passage.as_str()) {
                    return Err(VerifyError::MissingPassage {
                        document_id: entry.id.clone(),
                        passage: passage.clone(),
                    });
                }
            }
            if entry
                .supports
                .iter()
                .any(|passage| entry.contradicts.contains(passage))
            {
                return Err(VerifyError::ConflictingPassage {
                    document_id: entry.id.clone(),
                });
            }
            documents.insert(
                entry.id.clone(),
                VerifiedDocument {
                    date: parse_date(&document.date).expect("evidence dates are validated above"),
                    supports: entry.supports.clone(),
                    contradicts: entry.contradicts.clone(),
                },
            );
            edges.push((entry.id.as_str(), entry.copies.as_deref()));
        }
        for (index, document) in evidence.documents.iter().enumerate() {
            if !matched.contains(&index) {
                return Err(VerifyError::UnmatchedEvidenceDocument {
                    publication: document.publication.clone(),
                    date: document.date.clone(),
                });
            }
        }
        let roots = resolve_sources(&edges).map_err(VerifyError::Graph)?;
        for entry in &ledger.documents {
            if let Some(cited) = &entry.copies {
                let cited_date = &documents
                    .get(cited)
                    .expect("resolved citations exist in the ledger")
                    .date;
                let own_date = &documents
                    .get(&entry.id)
                    .expect("ledger entries exist in the document map")
                    .date;
                if cited_date > own_date {
                    return Err(VerifyError::NonChronologicalCitation {
                        document_id: entry.id.clone(),
                        cited_id: cited.clone(),
                    });
                }
            }
        }
        Ok(Self { documents, roots })
    }

    pub fn assessment(&self) -> Assessment {
        let supporting = self.origins_for(Verdict::Supported);
        let contradicting = self.origins_for(Verdict::Contradicted);
        let verdict = if !contradicting.is_empty() {
            Verdict::Contradicted
        } else if !supporting.is_empty() {
            Verdict::Supported
        } else {
            Verdict::Unsupported
        };
        Assessment {
            verdict,
            supporting_observations: supporting.len(),
            contradicting_observations: contradicting.len(),
        }
    }

    fn origins_for(&self, verdict: Verdict) -> BTreeSet<String> {
        let mut origins = BTreeSet::new();
        for (id, document) in &self.documents {
            let has_evidence = match verdict {
                Verdict::Supported => !document.supports.is_empty(),
                Verdict::Contradicted => !document.contradicts.is_empty(),
                Verdict::Unsupported => false,
            };
            if has_evidence {
                origins.insert(
                    self.roots
                        .get(id)
                        .expect("every ledger document resolves to an origin")
                        .clone(),
                );
            }
        }
        origins
    }

    pub fn verify_answer(&self, answer: &Answer) -> Result<VerifiedAnswer, AnswerError> {
        let expected = self.assessment();
        if answer.verdict != expected.verdict {
            return Err(AnswerError::IncorrectVerdict {
                expected: expected.verdict,
                actual: answer.verdict,
            });
        }
        let mut origins = BTreeSet::new();
        if answer.verdict == Verdict::Unsupported {
            if !answer.citations.is_empty() {
                return Err(AnswerError::UnexpectedCitations);
            }
        } else {
            for citation in &answer.citations {
                let document = self.documents.get(&citation.document_id).ok_or_else(|| {
                    AnswerError::UnknownDocument {
                        document_id: citation.document_id.clone(),
                    }
                })?;
                let passages = if answer.verdict == Verdict::Supported {
                    &document.supports
                } else {
                    &document.contradicts
                };
                if !passages.contains(&citation.passage) {
                    return Err(AnswerError::WrongPassage {
                        document_id: citation.document_id.clone(),
                        passage: citation.passage.clone(),
                    });
                }
                origins.insert(
                    self.roots
                        .get(&citation.document_id)
                        .expect("verified documents resolve to an origin")
                        .clone(),
                );
            }
        }
        let expected_origins = self.origins_for(answer.verdict);
        let expected_observations = expected_origins.len();
        if answer.observations != expected_observations {
            return Err(AnswerError::IncorrectObservationCount {
                expected: expected_observations,
                actual: answer.observations,
            });
        }
        let missing: Vec<String> = expected_origins.difference(&origins).cloned().collect();
        if !missing.is_empty() {
            return Err(AnswerError::MissingOrigins { origins: missing });
        }
        Ok(VerifiedAnswer {
            verdict: answer.verdict,
            observations: origins.len(),
            origins: origins.into_iter().collect(),
        })
    }
}

/// Result of the naive scorer that counts every citation as one observation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NaiveScore {
    pub verdict: Verdict,
    pub observations: usize,
}

/// Scores an answer by citation count alone: any citation is support and each citation counts once.
pub fn naive_score(answer: &Answer) -> NaiveScore {
    if answer.citations.is_empty() {
        NaiveScore {
            verdict: Verdict::Unsupported,
            observations: 0,
        }
    } else {
        NaiveScore {
            verdict: Verdict::Supported,
            observations: answer.citations.len(),
        }
    }
}

/// A released evidence packet, its source ledger and a reference answer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fixture {
    pub name: String,
    pub evidence: Evidence,
    pub ledger: SourceLedger,
    pub answer: Answer,
}

/// Comparison of the naive scorer with the verified assessment for one fixture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaseReport {
    pub name: String,
    pub verified_verdict: Verdict,
    pub verified_observations: usize,
    pub naive_verdict: Verdict,
    pub naive_observations: usize,
    pub claim_correct: bool,
    /// Naive observation count minus the verified count.
    pub source_count_error: i64,
}

/// Naive scorer results with claim accuracy and source-count error reported separately.
#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    pub cases: Vec<CaseReport>,
    /// Share of fixtures where the naive verdict matches the verified assessment.
    pub claim_accuracy: f64,
    /// Mean absolute difference between naive and verified observation counts.
    pub source_count_error: f64,
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "{:<24} {:<28} {:<28} {:>11}",
            "fixture", "verified", "naive", "count error"
        )?;
        for case in &self.cases {
            let verified_verdict = case.verified_verdict;
            let verified_observations = case.verified_observations;
            let naive_verdict = case.naive_verdict;
            let naive_observations = case.naive_observations;
            let name = &case.name;
            let error = case.source_count_error;
            writeln!(
                f,
                "{name:<24} {:<28} {:<28} {error:>+11}",
                format!("{verified_verdict} ({verified_observations})"),
                format!("{naive_verdict} ({naive_observations})"),
            )?;
        }
        let claim_accuracy = self.claim_accuracy;
        let source_count_error = self.source_count_error;
        writeln!(f, "claim accuracy: {claim_accuracy:.2}")?;
        write!(
            f,
            "source-count error (mean absolute): {source_count_error:.2}"
        )
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum EvaluationError {
    Verify(VerifyError),
    Answer(AnswerError),
}

/// Scores every fixture with the naive citation-count scorer and compares it to the verified assessment.
pub fn evaluate(fixtures: &[Fixture]) -> Result<Report, EvaluationError> {
    let mut cases = Vec::with_capacity(fixtures.len());
    let mut correct = 0usize;
    let mut absolute_error = 0usize;
    for fixture in fixtures {
        let verifier =
            Verifier::new(&fixture.evidence, &fixture.ledger).map_err(EvaluationError::Verify)?;
        let verified = verifier
            .verify_answer(&fixture.answer)
            .map_err(EvaluationError::Answer)?;
        let naive = naive_score(&fixture.answer);
        let claim_correct = naive.verdict == verified.verdict;
        let error = naive.observations as i64 - verified.observations as i64;
        if claim_correct {
            correct += 1;
        }
        absolute_error += error.unsigned_abs() as usize;
        cases.push(CaseReport {
            name: fixture.name.clone(),
            verified_verdict: verified.verdict,
            verified_observations: verified.observations,
            naive_verdict: naive.verdict,
            naive_observations: naive.observations,
            claim_correct,
            source_count_error: error,
        });
    }
    let total = fixtures.len();
    let (claim_accuracy, source_count_error) = if total == 0 {
        (0.0, 0.0)
    } else {
        (
            correct as f64 / total as f64,
            absolute_error as f64 / total as f64,
        )
    };
    Ok(Report {
        cases,
        claim_accuracy,
        source_count_error,
    })
}
