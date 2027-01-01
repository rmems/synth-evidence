use synth_evidence::GraphError;
use synth_evidence::fixtures::baseline_fixtures;
use synth_evidence::verify::{
    Answer, AnswerError, Citation, Fixture, Verdict, Verifier, VerifyError, evaluate,
};
use synth_evidence::verify::{Evidence, LedgerEntry, SourceLedger};
use synth_evidence::{Scenario, generate};

fn fixture(name: &str) -> Fixture {
    baseline_fixtures()
        .unwrap()
        .into_iter()
        .find(|fixture| fixture.name == name)
        .unwrap()
}

#[test]
fn baseline_fixtures_assess_claim_support() {
    let expected = [
        ("direct_source", Verdict::Supported, 1, 0, 1),
        ("syndicated_copy", Verdict::Supported, 1, 0, 1),
        ("two_independent_sources", Verdict::Supported, 2, 0, 2),
        ("contradiction", Verdict::Contradicted, 1, 1, 1),
        ("related_not_supporting", Verdict::Unsupported, 0, 0, 0),
    ];
    let fixtures = baseline_fixtures().unwrap();
    assert_eq!(fixtures.len(), expected.len());
    for (name, verdict, supporting, contradicting, observations) in expected {
        let case = fixtures
            .iter()
            .find(|fixture| fixture.name == name)
            .unwrap();
        let verifier = Verifier::new(&case.evidence, &case.ledger).unwrap();
        let assessment = verifier.assessment();
        assert_eq!(assessment.verdict, verdict, "{name}");
        assert_eq!(assessment.supporting_observations, supporting, "{name}");
        assert_eq!(
            assessment.contradicting_observations, contradicting,
            "{name}"
        );
        let verified = verifier.verify_answer(&case.answer).unwrap();
        assert_eq!(verified.verdict, verdict, "{name}");
        assert_eq!(verified.observations, observations, "{name}");
    }
}

#[test]
fn rejects_valid_document_with_wrong_passage() {
    let direct = fixture("direct_source");
    let verifier = Verifier::new(&direct.evidence, &direct.ledger).unwrap();
    let related_passage = "Lake Nera draws meteor watchers every spring, and the old observatory dome is open to visitors on weekends.";
    let wrong_passage = Answer {
        verdict: Verdict::Supported,
        observations: 1,
        citations: vec![Citation {
            document_id: "src-01".into(),
            passage: related_passage.into(),
        }],
    };
    assert_eq!(
        verifier.verify_answer(&wrong_passage),
        Err(AnswerError::WrongPassage {
            document_id: "src-01".into(),
            passage: related_passage.into(),
        })
    );

    let related = fixture("related_not_supporting");
    let verifier = Verifier::new(&related.evidence, &related.ledger).unwrap();
    let passage = related.evidence.documents[0].text.clone();
    let answer = Answer {
        verdict: Verdict::Supported,
        observations: 1,
        citations: vec![Citation {
            document_id: "src-01".into(),
            passage: passage.clone(),
        }],
    };
    assert_eq!(
        verifier.verify_answer(&answer),
        Err(AnswerError::IncorrectVerdict {
            expected: Verdict::Unsupported,
            actual: Verdict::Supported,
        })
    );

    let copies = fixture("syndicated_copy");
    let verifier = Verifier::new(&copies.evidence, &copies.ledger).unwrap();
    let fabricated_passage = "A green meteor was seen over Lake Nera by a visiting astronomer.";
    let fabricated = Answer {
        verdict: Verdict::Supported,
        observations: 1,
        citations: vec![Citation {
            document_id: "src-01".into(),
            passage: fabricated_passage.into(),
        }],
    };
    assert_eq!(
        verifier.verify_answer(&fabricated),
        Err(AnswerError::WrongPassage {
            document_id: "src-01".into(),
            passage: fabricated_passage.into(),
        })
    );
    let unknown = Answer {
        verdict: Verdict::Supported,
        observations: 1,
        citations: vec![Citation {
            document_id: "src-99".into(),
            passage: fabricated_passage.into(),
        }],
    };
    assert_eq!(
        verifier.verify_answer(&unknown),
        Err(AnswerError::UnknownDocument {
            document_id: "src-99".into(),
        })
    );
}

#[test]
fn citation_order_and_duplicate_copies_never_increase_support() {
    let case = fixture("syndicated_copy");
    let verifier = Verifier::new(&case.evidence, &case.ledger).unwrap();
    let citations = case.answer.citations.clone();
    assert_eq!(citations.len(), 3);

    let forward = verifier.verify_answer(&case.answer).unwrap();
    assert_eq!(forward.verdict, Verdict::Supported);
    assert_eq!(forward.observations, 1);
    assert_eq!(forward.origins, vec!["src-01".to_string()]);

    for citation in &citations {
        let single = Answer {
            verdict: Verdict::Supported,
            observations: 1,
            citations: vec![citation.clone()],
        };
        assert_eq!(verifier.verify_answer(&single).unwrap(), forward);
    }

    let mut duplicated = citations.clone();
    duplicated.reverse();
    duplicated.extend(citations.iter().cloned());
    let mut answer = case.answer.clone();
    answer.citations = duplicated;
    assert_eq!(verifier.verify_answer(&answer).unwrap(), forward);

    answer.observations = 3;
    assert_eq!(
        verifier.verify_answer(&answer),
        Err(AnswerError::IncorrectObservationCount {
            expected: 1,
            actual: 3,
        })
    );
    answer.observations = 0;
    assert_eq!(
        verifier.verify_answer(&answer),
        Err(AnswerError::IncorrectObservationCount {
            expected: 1,
            actual: 0,
        })
    );

    let contradiction = fixture("contradiction");
    let verifier = Verifier::new(&contradiction.evidence, &contradiction.ledger).unwrap();
    let wrong_verdict = Answer {
        verdict: Verdict::Supported,
        observations: 1,
        citations: vec![Citation {
            document_id: "src-01".into(),
            passage:
                "At 21:14 UTC on April 12 our ridge camera recorded a green meteor over Lake Nera."
                    .into(),
        }],
    };
    assert_eq!(
        verifier.verify_answer(&wrong_verdict),
        Err(AnswerError::IncorrectVerdict {
            expected: Verdict::Contradicted,
            actual: Verdict::Supported,
        })
    );
}

#[test]
fn ledger_validation_rejects_inconsistent_provenance() {
    let case = fixture("syndicated_copy");

    let mut schema = case.ledger.clone();
    schema.schema_version = 2;
    assert_eq!(
        Verifier::new(&case.evidence, &schema).unwrap_err(),
        VerifyError::UnsupportedSchema(2)
    );

    let mut dangling = case.ledger.clone();
    dangling
        .documents
        .iter_mut()
        .find(|entry| entry.id == "src-03")
        .unwrap()
        .copies = Some("src-99".into());
    assert_eq!(
        Verifier::new(&case.evidence, &dangling).unwrap_err(),
        VerifyError::Graph(GraphError::Dangling("src-99".into()))
    );

    let mut cycle = case.ledger.clone();
    cycle
        .documents
        .iter_mut()
        .find(|entry| entry.id == "src-01")
        .unwrap()
        .copies = Some("src-03".into());
    assert_eq!(
        Verifier::new(&case.evidence, &cycle).unwrap_err(),
        VerifyError::Graph(GraphError::Cycle("src-01".into()))
    );

    let mut invalid_date = case.clone();
    for document in &mut invalid_date.evidence.documents {
        if document.publication == "Valley Sky Newsletter" {
            document.date = "2031-4-13".into();
        }
    }
    for entry in &mut invalid_date.ledger.documents {
        if entry.id == "src-02" {
            entry.date = "2031-4-13".into();
        }
    }
    assert_eq!(
        Verifier::new(&invalid_date.evidence, &invalid_date.ledger).unwrap_err(),
        VerifyError::InvalidDate {
            publication: "Valley Sky Newsletter".into(),
            date: "2031-4-13".into(),
        }
    );

    let mut early_copy = case.clone();
    for document in &mut early_copy.evidence.documents {
        if document.publication == "Valley Sky Newsletter" {
            document.date = "2031-04-11".into();
        }
    }
    for entry in &mut early_copy.ledger.documents {
        if entry.id == "src-02" {
            entry.date = "2031-04-11".into();
        }
    }
    assert_eq!(
        Verifier::new(&early_copy.evidence, &early_copy.ledger).unwrap_err(),
        VerifyError::NonChronologicalCitation {
            document_id: "src-02".into(),
            cited_id: "src-01".into(),
        }
    );

    let mut missing_passage = case.ledger.clone();
    let entry = missing_passage
        .documents
        .iter_mut()
        .find(|entry| entry.id == "src-02")
        .unwrap();
    entry.supports = vec!["A passage that is not in the released document.".into()];
    assert_eq!(
        Verifier::new(&case.evidence, &missing_passage).unwrap_err(),
        VerifyError::MissingPassage {
            document_id: "src-02".into(),
            passage: "A passage that is not in the released document.".into(),
        }
    );

    let mut conflicting = case.ledger.clone();
    let entry = conflicting
        .documents
        .iter_mut()
        .find(|entry| entry.id == "src-01")
        .unwrap();
    let passage = entry.supports[0].clone();
    entry.contradicts.push(passage);
    assert_eq!(
        Verifier::new(&case.evidence, &conflicting).unwrap_err(),
        VerifyError::ConflictingPassage {
            document_id: "src-01".into(),
        }
    );

    let mut unmatched = case.ledger.clone();
    unmatched
        .documents
        .iter_mut()
        .find(|entry| entry.id == "src-03")
        .unwrap()
        .publication = "Unknown Gazette".into();
    assert_eq!(
        Verifier::new(&case.evidence, &unmatched).unwrap_err(),
        VerifyError::UnmatchedLedgerEntry("src-03".into())
    );

    let mut missing_ledger = case.ledger.clone();
    missing_ledger
        .documents
        .retain(|entry| entry.id != "src-03");
    assert_eq!(
        Verifier::new(&case.evidence, &missing_ledger).unwrap_err(),
        VerifyError::UnmatchedEvidenceDocument {
            publication: "North Shore Newsletter".into(),
            date: "2031-04-14".into(),
        }
    );

    let mut duplicated_evidence = case.evidence.clone();
    duplicated_evidence
        .documents
        .push(duplicated_evidence.documents[0].clone());
    assert_eq!(
        Verifier::new(&duplicated_evidence, &case.ledger).unwrap_err(),
        VerifyError::DuplicateEvidenceDocument {
            publication: duplicated_evidence.documents[0].publication.clone(),
            date: duplicated_evidence.documents[0].date.clone(),
        }
    );

    let mut duplicated_target = case.ledger.clone();
    let mut duplicate = duplicated_target.documents[0].clone();
    duplicate.id = "src-99".into();
    duplicated_target.documents.push(duplicate);
    assert_eq!(
        Verifier::new(&case.evidence, &duplicated_target).unwrap_err(),
        VerifyError::DuplicateLedgerTarget("src-99".into())
    );
}

#[test]
fn naive_count_scorer_fails_on_syndicated_fixture() {
    let fixtures = baseline_fixtures().unwrap();
    let report = evaluate(&fixtures).unwrap();
    assert_eq!(report.cases.len(), 5);

    let syndicated = report
        .cases
        .iter()
        .find(|case| case.name == "syndicated_copy")
        .unwrap();
    assert_eq!(syndicated.verified_verdict, Verdict::Supported);
    assert_eq!(syndicated.verified_observations, 1);
    assert_eq!(syndicated.naive_verdict, Verdict::Supported);
    assert_eq!(syndicated.naive_observations, 3);
    assert!(syndicated.claim_correct);
    assert_eq!(syndicated.source_count_error, 2);

    let independent = report
        .cases
        .iter()
        .find(|case| case.name == "two_independent_sources")
        .unwrap();
    assert!(independent.claim_correct);
    assert_eq!(independent.source_count_error, 1);

    let contradiction = report
        .cases
        .iter()
        .find(|case| case.name == "contradiction")
        .unwrap();
    assert_eq!(contradiction.verified_verdict, Verdict::Contradicted);
    assert_eq!(contradiction.naive_verdict, Verdict::Supported);
    assert!(!contradiction.claim_correct);
    assert_eq!(contradiction.source_count_error, 0);

    assert_eq!(report.claim_accuracy, 0.8);
    assert_eq!(report.source_count_error, 0.6);

    let rendered = report.to_string();
    assert!(rendered.contains("claim accuracy: 0.80"));
    assert!(rendered.contains("source-count error (mean absolute): 0.60"));
}

#[test]
fn incomplete_citations_are_rejected() {
    let direct = fixture("direct_source");
    let verifier = Verifier::new(&direct.evidence, &direct.ledger).unwrap();
    let uncited = Answer {
        verdict: Verdict::Supported,
        observations: 0,
        citations: Vec::new(),
    };
    assert_eq!(
        verifier.verify_answer(&uncited),
        Err(AnswerError::IncorrectObservationCount {
            expected: 1,
            actual: 0,
        })
    );
    let claimed = Answer {
        verdict: Verdict::Supported,
        observations: 1,
        citations: Vec::new(),
    };
    assert_eq!(
        verifier.verify_answer(&claimed),
        Err(AnswerError::MissingOrigins {
            origins: vec!["src-01".into()],
        })
    );
    let wrong_verdict = Answer {
        verdict: Verdict::Contradicted,
        observations: 1,
        citations: direct.answer.citations.clone(),
    };
    assert_eq!(
        verifier.verify_answer(&wrong_verdict),
        Err(AnswerError::IncorrectVerdict {
            expected: Verdict::Supported,
            actual: Verdict::Contradicted,
        })
    );

    let independent = fixture("two_independent_sources");
    let verifier = Verifier::new(&independent.evidence, &independent.ledger).unwrap();
    let origin_citation = independent
        .answer
        .citations
        .iter()
        .find(|citation| citation.document_id == "src-01")
        .unwrap()
        .clone();
    let partial = Answer {
        verdict: Verdict::Supported,
        observations: 1,
        citations: vec![origin_citation],
    };
    assert_eq!(
        verifier.verify_answer(&partial),
        Err(AnswerError::IncorrectObservationCount {
            expected: 2,
            actual: 1,
        })
    );
    let mut claimed = independent.answer.clone();
    claimed
        .citations
        .retain(|citation| citation.document_id != "src-03");
    assert_eq!(
        verifier.verify_answer(&claimed),
        Err(AnswerError::MissingOrigins {
            origins: vec!["src-03".into()],
        })
    );
}

#[test]
fn verifies_released_generator_packet() {
    for (scenario, expected) in [(Scenario::Copies, 1), (Scenario::Independent, 2)] {
        let bundle = generate(scenario, 42).unwrap();
        let evidence: Evidence = serde_json::from_slice(&bundle.reader).unwrap();
        let answer: serde_json::Value = serde_json::from_slice(&bundle.answer).unwrap();
        let document_ids: Vec<String> = answer["document_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|id| id.as_str().unwrap().to_owned())
            .collect();
        let documents = evidence
            .documents
            .iter()
            .zip(&document_ids)
            .map(|(document, id)| LedgerEntry {
                id: id.clone(),
                publication: document.publication.clone(),
                date: document.date.clone(),
                copies: match id.as_str() {
                    "src-02" => Some("src-01".to_owned()),
                    "src-03" if matches!(scenario, Scenario::Copies) => Some("src-02".to_owned()),
                    _ => None,
                },
                supports: vec![document.text.clone()],
                contradicts: Vec::new(),
            })
            .collect();
        let ledger = SourceLedger {
            schema_version: 1,
            documents,
        };
        let verifier = Verifier::new(&evidence, &ledger).unwrap();
        let assessment = verifier.assessment();
        assert_eq!(assessment.verdict, Verdict::Supported);
        assert_eq!(assessment.supporting_observations, expected);
        assert_eq!(answer["observations"], expected);
        let submission = Answer {
            verdict: Verdict::Supported,
            observations: expected,
            citations: document_ids
                .iter()
                .zip(&evidence.documents)
                .map(|(id, document)| Citation {
                    document_id: id.clone(),
                    passage: document.text.clone(),
                })
                .collect(),
        };
        let verified = verifier.verify_answer(&submission).unwrap();
        assert_eq!(verified.observations, expected);
    }
}
