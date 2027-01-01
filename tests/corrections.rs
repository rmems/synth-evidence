use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs;
use std::process::Command;
use synth_evidence::asof::{Assertion, Corpus, Document, Kind, replay_as_of};
use synth_evidence::{AsOfError, correction_corpus, correction_pair};

fn parse(bytes: &[u8]) -> Value {
    serde_json::from_slice(bytes).unwrap()
}

fn reader_doc<'a>(reader: &'a Value, id: &str) -> &'a Value {
    reader["documents"]
        .as_array()
        .unwrap()
        .iter()
        .find(|document| document["id"] == id)
        .unwrap_or_else(|| panic!("missing document {id}"))
}

fn resolution<'a>(answer: &'a Value, id: &str) -> &'a Value {
    answer["assertions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|assertion| assertion["id"] == id)
        .unwrap_or_else(|| panic!("missing assertion {id}"))
}

fn assertion(id: &str, claim: &str, value: &str) -> Assertion {
    Assertion {
        id: id.into(),
        claim: claim.into(),
        value: value.into(),
    }
}

fn observation(id: &str, available_on: &str, assertion: Assertion) -> Document {
    Document {
        id: id.into(),
        publication: format!("Publication {id}"),
        observed_on: "2031-05-01".into(),
        available_on: available_on.into(),
        kind: Kind::Observation,
        text: format!("Observation from {id}."),
        assertions: vec![assertion],
        cites: vec![],
        repeats: vec![],
        supersedes: vec![],
    }
}

#[test]
fn correction_pair_keeps_originals_and_excludes_future_evidence() {
    let pair = correction_pair("2031-04-20", "2031-04-21").unwrap();
    let before_reader = parse(&pair.before.reader);
    let before_answer = parse(&pair.before.answer);
    let after_reader = parse(&pair.after.reader);
    let after_answer = parse(&pair.after.answer);

    let before_text = pair
        .before
        .reader
        .iter()
        .map(|&b| b as char)
        .collect::<String>();
    for future in [
        "doc-04",
        "doc-05",
        "doc-06",
        "doc-07",
        "-3.6 mag",
        "Larch Point Observatory Bulletin Correction",
        "Larch Point Observatory Bulletin Retraction",
        "2031-04-21",
        "2031-04-25",
        "2031-04-26",
        "failed verification",
    ] {
        assert!(!before_text.contains(future), "before view leaked {future}");
    }
    assert_eq!(
        before_reader["documents"]
            .as_array()
            .unwrap()
            .iter()
            .map(|document| document["id"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["doc-01", "doc-03", "doc-02"]
    );
    assert_eq!(before_answer["selected"]["peak-brightness"], "-3.8 mag");
    assert_eq!(
        resolution(&before_answer, "a-larch-orig")["status"],
        "active"
    );

    // The after-correction view keeps the original document next to its correction.
    let original = reader_doc(&after_reader, "doc-01");
    assert_eq!(original["available_on"], "2031-04-13");
    assert_eq!(original["observed_on"], "2031-04-12");
    assert_eq!(original["assertions"][0]["value"], "-4.2 mag");
    assert!(
        original["text"]
            .as_str()
            .unwrap()
            .contains("-4.2 magnitude")
    );

    let correction = reader_doc(&after_reader, "doc-04");
    assert_eq!(correction["kind"], "correction");
    assert_eq!(correction["observed_on"], "2031-04-12");
    assert_eq!(correction["available_on"], "2031-04-21");
    assert_eq!(correction["supersedes"], json!(["a-larch-orig"]));
    assert_eq!(correction["assertions"][0]["value"], "-3.6 mag");

    // The copy published the same day repeats the old assertion without reviving it.
    let copy = reader_doc(&after_reader, "doc-05");
    assert_eq!(copy["kind"], "copy");
    assert_eq!(copy["repeats"], json!(["a-larch-orig"]));
    assert_eq!(copy["available_on"], "2031-04-21");

    assert_eq!(
        resolution(&after_answer, "a-larch-orig")["status"],
        "superseded"
    );
    assert_eq!(
        resolution(&after_answer, "a-larch-orig")["superseded_by"],
        "doc-04"
    );
    assert_eq!(
        resolution(&after_answer, "a-larch-corrected")["status"],
        "active"
    );
    assert_eq!(after_answer["selected"]["peak-brightness"], "-3.6 mag");
    assert_eq!(after_answer["assertions"].as_array().unwrap().len(), 3);
    let candidates = after_answer["conflicts"][0]["candidates"]
        .as_array()
        .unwrap();
    assert_eq!(candidates[0]["assertion"], "a-larch-corrected");
    assert_eq!(candidates[1]["assertion"], "a-northshore");
}

#[test]
fn delayed_correction_reveals_only_after_it_becomes_available() {
    let corpus = correction_corpus();
    let early = replay_as_of(&corpus, "2031-04-13").unwrap();
    let early_reader = parse(&early.reader);
    let early_answer = parse(&early.answer);
    assert_eq!(early_reader["documents"].as_array().unwrap().len(), 1);
    assert_eq!(early_answer["selected"]["peak-brightness"], "-4.2 mag");
    assert_eq!(early_answer["conflicts"], json!([]));

    let just_before = replay_as_of(&corpus, "2031-04-20").unwrap();
    let just_before_answer = parse(&just_before.answer);
    assert_eq!(
        resolution(&just_before_answer, "a-larch-orig")["status"],
        "active"
    );
    assert_eq!(
        just_before_answer["selected"]["peak-brightness"],
        "-3.8 mag"
    );

    let after = replay_as_of(&corpus, "2031-04-21").unwrap();
    let after_reader = parse(&after.reader);
    let after_answer = parse(&after.answer);
    let correction = reader_doc(&after_reader, "doc-04");
    assert_eq!(correction["observed_on"], "2031-04-12");
    assert_eq!(correction["available_on"], "2031-04-21");
    assert_eq!(
        resolution(&after_answer, "a-larch-orig")["status"],
        "superseded"
    );
    assert_eq!(after_answer["selected"]["peak-brightness"], "-3.6 mag");
}

#[test]
fn retraction_removes_the_corrected_claim_and_copies_cannot_restore_it() {
    let pair = correction_pair("2031-04-24", "2031-04-26").unwrap();
    let before_answer = parse(&pair.before.answer);
    let after_reader = parse(&pair.after.reader);
    let after_answer = parse(&pair.after.answer);

    let before_text = pair
        .before
        .reader
        .iter()
        .map(|&b| b as char)
        .collect::<String>();
    for future in [
        "doc-06",
        "doc-07",
        "Larch Point Observatory Bulletin Retraction",
        "2031-04-25",
        "2031-04-26",
        "failed verification",
    ] {
        assert!(
            !before_text.contains(future),
            "before retraction leaked {future}"
        );
    }
    assert_eq!(
        resolution(&before_answer, "a-larch-corrected")["status"],
        "active"
    );
    assert_eq!(before_answer["selected"]["peak-brightness"], "-3.6 mag");

    // Originals and the corrected document remain visible after the retraction.
    assert_eq!(
        reader_doc(&after_reader, "doc-01")["assertions"][0]["value"],
        "-4.2 mag"
    );
    assert_eq!(
        reader_doc(&after_reader, "doc-04")["assertions"][0]["value"],
        "-3.6 mag"
    );
    let retraction = reader_doc(&after_reader, "doc-06");
    assert_eq!(retraction["kind"], "retraction");
    assert_eq!(retraction["supersedes"], json!(["a-larch-corrected"]));
    let late_copy = reader_doc(&after_reader, "doc-07");
    assert_eq!(late_copy["kind"], "copy");
    assert_eq!(late_copy["repeats"], json!(["a-larch-corrected"]));
    assert_eq!(late_copy["available_on"], "2031-04-26");

    assert_eq!(
        resolution(&after_answer, "a-larch-corrected")["status"],
        "retracted"
    );
    assert_eq!(
        resolution(&after_answer, "a-larch-corrected")["superseded_by"],
        "doc-06"
    );
    assert_eq!(
        resolution(&after_answer, "a-larch-orig")["status"],
        "superseded"
    );
    assert_eq!(
        resolution(&after_answer, "a-northshore")["status"],
        "active"
    );
    assert_eq!(after_answer["selected"]["peak-brightness"], "-3.8 mag");
    assert_eq!(after_answer["conflicts"], json!([]));
}

#[test]
fn simultaneous_publications_follow_kind_precedence_then_id() {
    // The retraction has the smaller ID but still applies after the correction.
    let corpus = Corpus {
        documents: vec![
            observation(
                "doc-01",
                "2031-05-01",
                assertion("a-orig", "measurement", "10"),
            ),
            Document {
                id: "doc-z".into(),
                publication: "Correction".into(),
                observed_on: "2031-05-01".into(),
                available_on: "2031-05-02".into(),
                kind: Kind::Correction,
                text: "Corrected value.".into(),
                assertions: vec![assertion("a-corrected", "measurement", "12")],
                cites: vec![],
                repeats: vec![],
                supersedes: vec!["a-orig".into()],
            },
            Document {
                id: "doc-a".into(),
                publication: "Retraction".into(),
                observed_on: "2031-05-01".into(),
                available_on: "2031-05-02".into(),
                kind: Kind::Retraction,
                text: "Withdrawn.".into(),
                assertions: vec![],
                cites: vec![],
                repeats: vec![],
                supersedes: vec!["a-corrected".into()],
            },
        ],
    };
    let view = replay_as_of(&corpus, "2031-05-02").unwrap();
    let answer = parse(&view.answer);
    assert_eq!(resolution(&answer, "a-orig")["status"], "superseded");
    assert_eq!(resolution(&answer, "a-corrected")["status"], "retracted");
    assert_eq!(resolution(&answer, "a-corrected")["superseded_by"], "doc-a");
    assert_eq!(answer["selected"]["measurement"], Value::Null);

    // Insertion order does not change either public or private output.
    let mut reversed = correction_corpus();
    reversed.documents.reverse();
    let normal = replay_as_of(&correction_corpus(), "2031-04-21").unwrap();
    let from_reversed = replay_as_of(&reversed, "2031-04-21").unwrap();
    assert_eq!(normal.reader, from_reversed.reader);
    assert_eq!(normal.answer, from_reversed.answer);
}

#[test]
fn conflicting_independent_sources_use_tie_rule() {
    // In the fixture, North Shore is newer than the original Larch Point claim.
    let corpus = correction_corpus();
    let view = replay_as_of(&corpus, "2031-04-20").unwrap();
    let answer = parse(&view.answer);
    assert_eq!(resolution(&answer, "a-larch-orig")["status"], "active");
    assert_eq!(resolution(&answer, "a-northshore")["status"], "active");
    let conflict = &answer["conflicts"][0];
    assert_eq!(conflict["claim"], "peak-brightness");
    assert_eq!(conflict["selected"], "a-northshore");
    assert_eq!(conflict["value"], "-3.8 mag");
    let candidates = conflict["candidates"].as_array().unwrap();
    assert_eq!(candidates.len(), 2);
    assert_eq!(candidates[0]["assertion"], "a-northshore");
    assert_eq!(candidates[1]["assertion"], "a-larch-orig");

    // Same-day independent assertions tie-break on ascending assertion ID.
    let same_day = Corpus {
        documents: vec![
            observation(
                "doc-b",
                "2031-06-01",
                assertion("b-second", "brightness", "-1.0 mag"),
            ),
            observation(
                "doc-a",
                "2031-06-01",
                assertion("a-first", "brightness", "-2.0 mag"),
            ),
        ],
    };
    let view = replay_as_of(&same_day, "2031-06-01").unwrap();
    let answer = parse(&view.answer);
    assert_eq!(answer["selected"]["brightness"], "-2.0 mag");
    let conflict = &answer["conflicts"][0];
    assert_eq!(conflict["selected"], "a-first");
    assert_eq!(conflict["value"], "-2.0 mag");
    let candidates = conflict["candidates"].as_array().unwrap();
    assert_eq!(candidates[0]["assertion"], "a-first");
    assert_eq!(candidates[1]["assertion"], "b-second");
}

#[test]
fn invalid_inputs_are_rejected() {
    assert!(matches!(
        correction_pair("2031-04-21", "2031-04-20"),
        Err(AsOfError::InvalidRange { .. })
    ));
    assert!(matches!(
        correction_pair("2031-04-20", "2031-4-21"),
        Err(AsOfError::InvalidDate(_))
    ));
    let corpus = Corpus {
        documents: vec![observation(
            "doc-01",
            "2031-05-01",
            assertion("a-orig", "measurement", "10"),
        )],
    };
    for invalid in ["2031-13-01", "2031-02-29", "2031-02-30", "2031-04-31"] {
        assert!(
            matches!(
                replay_as_of(&corpus, invalid),
                Err(AsOfError::InvalidDate(_))
            ),
            "{invalid} should be rejected"
        );
    }
    assert!(replay_as_of(&correction_corpus(), "2032-02-29").is_ok());
}

#[test]
fn forward_references_are_rejected() {
    let future_target = Corpus {
        documents: vec![
            Document {
                id: "doc-correction".into(),
                publication: "Correction".into(),
                observed_on: "2031-05-01".into(),
                available_on: "2031-05-02".into(),
                kind: Kind::Correction,
                text: "Corrected value.".into(),
                assertions: vec![assertion("a-new", "measurement", "12")],
                cites: vec![],
                repeats: vec![],
                supersedes: vec!["a-future".into()],
            },
            observation(
                "doc-observation",
                "2031-05-03",
                assertion("a-future", "measurement", "11"),
            ),
        ],
    };
    assert!(matches!(
        replay_as_of(&future_target, "2031-05-03"),
        Err(AsOfError::ForwardReference { ref document, ref target })
            if document == "doc-correction" && target == "a-future"
    ));

    // A same-day correction may not supersede an assertion from a later-applied correction.
    let same_day = Corpus {
        documents: vec![
            Document {
                id: "doc-a".into(),
                publication: "Correction A".into(),
                observed_on: "2031-05-01".into(),
                available_on: "2031-05-02".into(),
                kind: Kind::Correction,
                text: "First correction.".into(),
                assertions: vec![assertion("a-first", "measurement", "12")],
                cites: vec![],
                repeats: vec![],
                supersedes: vec!["a-later".into()],
            },
            Document {
                id: "doc-z".into(),
                publication: "Correction Z".into(),
                observed_on: "2031-05-01".into(),
                available_on: "2031-05-02".into(),
                kind: Kind::Correction,
                text: "Second correction.".into(),
                assertions: vec![assertion("a-later", "measurement", "13")],
                cites: vec![],
                repeats: vec![],
                supersedes: vec![],
            },
        ],
    };
    assert!(matches!(
        replay_as_of(&same_day, "2031-05-02"),
        Err(AsOfError::ForwardReference { ref document, ref target })
            if document == "doc-a" && target == "a-later"
    ));

    let future_cite = Corpus {
        documents: vec![
            Document {
                id: "doc-copy".into(),
                publication: "Copy".into(),
                observed_on: "2031-05-01".into(),
                available_on: "2031-05-02".into(),
                kind: Kind::Copy,
                text: "Copy of a future document.".into(),
                assertions: vec![],
                cites: vec!["doc-later".into()],
                repeats: vec![],
                supersedes: vec![],
            },
            observation(
                "doc-later",
                "2031-05-03",
                assertion("a-later", "measurement", "11"),
            ),
        ],
    };
    assert!(matches!(
        replay_as_of(&future_cite, "2031-05-03"),
        Err(AsOfError::ForwardReference { ref document, ref target })
            if document == "doc-copy" && target == "doc-later"
    ));
}

#[test]
fn cli_correction_pair_writes_replayable_views() {
    let base = tempfile::tempdir().unwrap();
    let run = |name: &str, before: &str, after: &str| {
        Command::new(env!("CARGO_BIN_EXE_synth-evidence"))
            .args(["correction", before, after])
            .arg(base.path().join(name))
            .status()
            .unwrap()
    };
    assert!(run("pair-a", "2031-04-20", "2031-04-21").success());
    assert!(run("pair-b", "2031-04-20", "2031-04-21").success());

    let names = ["before", "after"]
        .into_iter()
        .flat_map(|view| {
            ["reader.json", "answer.json", "manifest.json"].map(|file| format!("{view}/{file}"))
        })
        .collect::<Vec<_>>();
    for name in &names {
        let a = fs::read(base.path().join("pair-a").join(name)).unwrap();
        let b = fs::read(base.path().join("pair-b").join(name)).unwrap();
        assert_eq!(a, b, "{name} differs between replays");
    }

    for role in ["before", "after"] {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(base.path().join("pair-a").join(role))
                    .unwrap()
                    .permissions()
                    .mode()
                    & 0o077,
                0
            );
        }
        let dir = base.path().join("pair-a").join(role);
        let reader = fs::read(dir.join("reader.json")).unwrap();
        let answer = fs::read(dir.join("answer.json")).unwrap();
        let manifest = parse(&fs::read(dir.join("manifest.json")).unwrap());
        assert_eq!(manifest["schema_version"], 2);
        assert_eq!(manifest["kind"], "asof");
        assert_eq!(manifest["role"], role);
        assert_eq!(manifest["cutoff"], role_specific_cutoff(role));
        for (name, bytes) in [("reader.json", &reader), ("answer.json", &answer)] {
            assert_eq!(
                manifest["sha256"][name],
                format!("{:x}", Sha256::digest(bytes))
            );
        }
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            fs::metadata(base.path().join("pair-a"))
                .unwrap()
                .permissions()
                .mode()
                & 0o077,
            0
        );
    }

    // Existing packets are never overwritten.
    assert!(!run("pair-a", "2031-04-20", "2031-04-21").success());
    for name in &names {
        let a = fs::read(base.path().join("pair-a").join(name)).unwrap();
        let b = fs::read(base.path().join("pair-b").join(name)).unwrap();
        assert_eq!(a, b);
    }
    assert!(!run("invalid-range", "2031-04-21", "2031-04-20").success());
    assert!(!base.path().join("invalid-range").exists());
}

fn role_specific_cutoff(role: &str) -> &'static str {
    match role {
        "before" => "2031-04-20",
        "after" => "2031-04-21",
        _ => unreachable!(),
    }
}
