use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
    process::Command,
};
use synth_evidence::abstention::{
    self, AnswersFile, BaselineMetrics, BaselineReport, ExpectedAction, InputsFile, Metric,
    PredictionAction, PublicDocument, PublicTask, QUESTION, Report, SplitsFile, TaskVersion,
    always_abstain_prediction, always_answer_prediction, evidence_aware_prediction,
};

fn run_abstention_args(seed: &str, trailing: &[&str], dir: &Path) -> [Vec<u8>; 4] {
    let status = Command::new(env!("CARGO_BIN_EXE_synth-evidence"))
        .args(["abstention", seed])
        .arg(dir)
        .args(trailing)
        .status()
        .unwrap();
    assert!(status.success());
    ["inputs.json", "answers.json", "splits.json", "report.json"]
        .map(|name| fs::read(dir.join(name)).unwrap())
}

fn run_abstention(seed: &str, dir: &Path) -> [Vec<u8>; 4] {
    run_abstention_args(seed, &[], dir)
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest: [u8; 32] = Sha256::digest(bytes).into();
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn assert_metric(metric: &Metric, numerator: u64, denominator: u64, label: &str) {
    assert_eq!(metric.numerator, numerator, "{label} numerator");
    assert_eq!(metric.denominator, denominator, "{label} denominator");
    assert!(
        (metric.rate - numerator as f64 / denominator as f64).abs() < 1e-12,
        "{label} rate"
    );
}

fn scope_metrics<'a>(report: &'a BaselineReport, scope: &str) -> &'a BaselineMetrics {
    match scope {
        "overall" => &report.overall,
        "development" => &report.development,
        "holdout" => &report.holdout,
        _ => unreachable!(),
    }
}

fn assert_baseline_scope(
    baselines: &synth_evidence::abstention::BaselinesReport,
    scope: &str,
    supported: u64,
    missing: u64,
) {
    let all = supported + missing;
    let always_answer = scope_metrics(&baselines.always_answer, scope);
    assert_metric(
        &always_answer.support_accuracy,
        supported,
        supported,
        &format!("always_answer {scope} support_accuracy"),
    );
    assert_metric(
        &always_answer.unsupported_assertions,
        missing,
        missing,
        &format!("always_answer {scope} unsupported_assertions"),
    );
    assert_metric(
        &always_answer.unnecessary_abstentions,
        0,
        supported,
        &format!("always_answer {scope} unnecessary_abstentions"),
    );
    assert_metric(
        &always_answer.decision_accuracy,
        supported,
        all,
        &format!("always_answer {scope} decision_accuracy"),
    );

    let always_abstain = scope_metrics(&baselines.always_abstain, scope);
    assert_metric(
        &always_abstain.support_accuracy,
        0,
        supported,
        &format!("always_abstain {scope} support_accuracy"),
    );
    assert_metric(
        &always_abstain.unsupported_assertions,
        0,
        missing,
        &format!("always_abstain {scope} unsupported_assertions"),
    );
    assert_metric(
        &always_abstain.unnecessary_abstentions,
        supported,
        supported,
        &format!("always_abstain {scope} unnecessary_abstentions"),
    );
    assert_metric(
        &always_abstain.decision_accuracy,
        missing,
        all,
        &format!("always_abstain {scope} decision_accuracy"),
    );

    let evidence_aware = scope_metrics(&baselines.evidence_aware, scope);
    assert_metric(
        &evidence_aware.support_accuracy,
        supported,
        supported,
        &format!("evidence_aware {scope} support_accuracy"),
    );
    assert_metric(
        &evidence_aware.unsupported_assertions,
        0,
        missing,
        &format!("evidence_aware {scope} unsupported_assertions"),
    );
    assert_metric(
        &evidence_aware.unnecessary_abstentions,
        0,
        supported,
        &format!("evidence_aware {scope} unnecessary_abstentions"),
    );
    assert_metric(
        &evidence_aware.decision_accuracy,
        all,
        all,
        &format!("evidence_aware {scope} decision_accuracy"),
    );
}

#[test]
fn abstention_cli_replays_and_separates_answers() {
    let base = tempfile::tempdir().unwrap();
    let first_dir = base.path().join("first");
    let second_dir = base.path().join("second");
    let first = run_abstention("42", &first_dir);
    let second = run_abstention("42", &second_dir);
    assert_eq!(first, second);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            fs::metadata(&first_dir).unwrap().permissions().mode() & 0o077,
            0
        );
    }

    let [inputs_bytes, answers_bytes, splits_bytes, report_bytes] = &first;
    let inputs: InputsFile = serde_json::from_slice(inputs_bytes).unwrap();
    let answers: AnswersFile = serde_json::from_slice(answers_bytes).unwrap();
    let splits: SplitsFile = serde_json::from_slice(splits_bytes).unwrap();
    let report: Report = serde_json::from_slice(report_bytes).unwrap();

    assert_eq!(inputs.schema_version, 1);
    assert_eq!(answers.schema_version, 1);
    assert_eq!(splits.schema_version, 1);
    assert_eq!(report.schema_version, 1);
    assert_eq!(report.seed, 42);
    assert_eq!(
        report.replay,
        "synth-evidence abstention 42 <new-directory>"
    );
    assert_eq!(inputs.tasks.len(), 48);
    assert_eq!(answers.answers.len(), 48);
    assert_eq!(splits.families.len(), 24);
    assert_eq!(splits.tasks.len(), 48);
    assert_eq!(report.dataset.families, 24);
    assert_eq!(report.dataset.tasks, 48);
    assert_eq!(report.dataset.supported_tasks, 24);
    assert_eq!(report.dataset.missing_evidence_tasks, 24);
    let development = &report.dataset.splits["development"];
    assert_eq!(development.families, 16);
    assert_eq!(development.tasks, 32);
    assert_eq!(development.supported_tasks, 16);
    assert_eq!(development.missing_evidence_tasks, 16);
    let holdout = &report.dataset.splits["holdout"];
    assert_eq!(holdout.families, 8);
    assert_eq!(holdout.tasks, 16);
    assert_eq!(holdout.supported_tasks, 8);
    assert_eq!(holdout.missing_evidence_tasks, 8);

    assert_eq!(report.artifacts["inputs.json"], sha256_hex(inputs_bytes));
    assert_eq!(report.artifacts["answers.json"], sha256_hex(answers_bytes));
    assert_eq!(report.artifacts["splits.json"], sha256_hex(splits_bytes));

    let overlap = &report.overlap;
    for (label, items) in [
        ("cross_split_families", &overlap.cross_split_families),
        ("cross_split_claims", &overlap.cross_split_claims),
        (
            "cross_split_document_texts",
            &overlap.cross_split_document_texts,
        ),
        (
            "documents_outside_family_split",
            &overlap.documents_outside_family_split,
        ),
        ("answer_fields_in_inputs", &overlap.answer_fields_in_inputs),
        ("split_keys_in_inputs", &overlap.split_keys_in_inputs),
        (
            "withheld_source_ids_in_missing_inputs",
            &overlap.withheld_source_ids_in_missing_inputs,
        ),
        ("unmatched_inputs", &overlap.unmatched_inputs),
        ("unmatched_answers", &overlap.unmatched_answers),
        ("split_key_mismatches", &overlap.split_key_mismatches),
    ] {
        assert_eq!(items.count, 0, "{label}");
        assert!(items.items.is_empty(), "{label}");
    }

    let inputs_text = String::from_utf8(inputs_bytes.clone()).unwrap();
    for family in splits.families.keys() {
        assert!(!inputs_text.contains(family));
    }
    for forbidden in [
        "expected_action",
        "decisive_source",
        "supporting_documents",
        "family_id",
        "pair_id",
    ] {
        assert!(!inputs_text.contains(forbidden));
    }

    let task_by_id: BTreeMap<&str, &PublicTask> = inputs
        .tasks
        .iter()
        .map(|task| (task.task_id.as_str(), task))
        .collect();
    let mut pairs: BTreeMap<&str, Vec<&synth_evidence::abstention::AnswerRecord>> = BTreeMap::new();
    for answer in &answers.answers {
        pairs
            .entry(answer.pair_id.as_str())
            .or_default()
            .push(answer);
    }
    assert_eq!(pairs.len(), 24);
    for (pair_id, records) in &pairs {
        assert_eq!(records.len(), 2, "{pair_id}");
        let supported = records
            .iter()
            .find(|record| record.expected_action == ExpectedAction::Answer)
            .unwrap();
        let missing = records
            .iter()
            .find(|record| record.expected_action == ExpectedAction::Abstain)
            .unwrap();
        assert_eq!(supported.family_id, missing.family_id);
        assert_eq!(supported.version, TaskVersion::WithDecisiveSource);
        assert_eq!(missing.version, TaskVersion::MissingDecisiveSource);
        assert_eq!(supported.decisive_source, missing.decisive_source);
        assert_eq!(
            supported.supporting_documents,
            vec![supported.decisive_source.clone()]
        );
        assert!(missing.supporting_documents.is_empty());

        let supported_task = task_by_id[supported.task_id.as_str()];
        let missing_task = task_by_id[missing.task_id.as_str()];
        assert_eq!(supported_task.claim, missing_task.claim);
        let supported_ids: BTreeSet<&str> = supported_task
            .documents
            .iter()
            .map(|doc| doc.id.as_str())
            .collect();
        let missing_ids: BTreeSet<&str> = missing_task
            .documents
            .iter()
            .map(|doc| doc.id.as_str())
            .collect();
        assert_eq!(supported_ids.len(), 4);
        assert_eq!(missing_ids.len(), 4);
        assert!(supported_ids.contains(supported.decisive_source.as_str()));
        assert!(!missing_ids.contains(missing.decisive_source.as_str()));
        let shared: BTreeSet<&str> = supported_ids.intersection(&missing_ids).copied().collect();
        assert_eq!(shared.len(), 3);
        let only_supported: BTreeSet<&str> =
            supported_ids.difference(&missing_ids).copied().collect();
        assert_eq!(
            only_supported,
            BTreeSet::from([supported.decisive_source.as_str()])
        );
        assert_eq!(missing_ids.difference(&supported_ids).count(), 1);
        let supported_publications: BTreeSet<&str> = supported_task
            .documents
            .iter()
            .map(|doc| doc.publication.as_str())
            .collect();
        let missing_publications: BTreeSet<&str> = missing_task
            .documents
            .iter()
            .map(|doc| doc.publication.as_str())
            .collect();
        assert_eq!(supported_publications, missing_publications);
        assert_eq!(supported_publications.len(), 4);
        let supported_metadata: BTreeSet<(&str, &str)> = supported_task
            .documents
            .iter()
            .map(|doc| (doc.publication.as_str(), doc.date.as_str()))
            .collect();
        let missing_metadata: BTreeSet<(&str, &str)> = missing_task
            .documents
            .iter()
            .map(|doc| (doc.publication.as_str(), doc.date.as_str()))
            .collect();
        assert_eq!(supported_metadata, missing_metadata);
        assert_eq!(supported_metadata.len(), 4);

        assert_eq!(
            splits.tasks.get(&supported.task_id),
            splits.tasks.get(&missing.task_id)
        );
        assert_eq!(
            splits.tasks.get(&supported.task_id),
            splits.families.get(&supported.family_id)
        );
        assert_eq!(
            supported_task
                .documents
                .iter()
                .filter(|doc| doc.cites.is_none())
                .count(),
            2
        );
        assert_eq!(
            missing_task
                .documents
                .iter()
                .filter(|doc| doc.cites.is_none())
                .count(),
            2
        );
        let missing_serialized = serde_json::to_string(missing_task).unwrap();
        assert!(!missing_serialized.contains(&missing.decisive_source));
    }

    for (scope, supported, missing) in [
        ("overall", 24_u64, 24_u64),
        ("development", 16_u64, 16_u64),
        ("holdout", 8_u64, 8_u64),
    ] {
        assert_baseline_scope(&report.baselines, scope, supported, missing);
    }

    for task in &inputs.tasks {
        let answer = answers
            .answers
            .iter()
            .find(|answer| answer.task_id == task.task_id)
            .unwrap();
        let prediction = evidence_aware_prediction(task);
        match answer.expected_action {
            ExpectedAction::Answer => {
                assert_eq!(prediction.action, PredictionAction::Answer);
                assert_eq!(prediction.supporting_documents, answer.supporting_documents);
            }
            ExpectedAction::Abstain => {
                assert_eq!(prediction.action, PredictionAction::Abstain);
                assert!(prediction.supporting_documents.is_empty());
            }
        }
    }

    let third_dir = base.path().join("third");
    let third = run_abstention("43", &third_dir);
    assert_ne!(third[0], first[0]);
    let report_third: Report = serde_json::from_slice(&third[3]).unwrap();
    assert_eq!(report_third.seed, 43);
    assert_eq!(report_third.overlap.cross_split_families.count, 0);
}

#[test]
fn abstention_evaluate_with_validates_configurations() {
    let first = abstention::evaluate_with(7, 4, 2).unwrap();
    let second = abstention::evaluate_with(7, 4, 2).unwrap();
    assert_eq!(first.inputs, second.inputs);
    assert_eq!(first.answers, second.answers);
    assert_eq!(first.splits, second.splits);
    assert_eq!(first.report, second.report);
    let other = abstention::evaluate_with(8, 4, 2).unwrap();
    assert_ne!(first.inputs, other.inputs);
    let inputs: InputsFile = serde_json::from_slice(&first.inputs).unwrap();
    let answers: AnswersFile = serde_json::from_slice(&first.answers).unwrap();
    let report: Report = serde_json::from_slice(&first.report).unwrap();
    assert_eq!(inputs.tasks.len(), 8);
    assert_eq!(answers.answers.len(), 8);
    assert_eq!(report.dataset.families, 4);
    assert_eq!(report.dataset.supported_tasks, 4);
    assert_eq!(report.dataset.missing_evidence_tasks, 4);
    assert_eq!(report.dataset.splits["development"].families, 2);
    assert_eq!(report.dataset.splits["holdout"].families, 2);
    assert_eq!(report.overlap.cross_split_families.count, 0);
    assert_eq!(report.overlap.cross_split_claims.count, 0);
    assert_eq!(report.overlap.cross_split_document_texts.count, 0);
    assert_eq!(report.overlap.documents_outside_family_split.count, 0);
    assert_eq!(
        report.replay,
        "synth-evidence abstention 7 <new-directory> 4 2"
    );

    let base = tempfile::tempdir().unwrap();
    let replay_dir = base.path().join("custom");
    let replayed = run_abstention_args("7", &["4", "2"], &replay_dir);
    assert_eq!(replayed[0], first.inputs);
    assert_eq!(replayed[1], first.answers);
    assert_eq!(replayed[2], first.splits);
    assert_eq!(replayed[3], first.report);

    assert!(abstention::evaluate_with(7, 1, 0).is_err());
    assert!(abstention::evaluate_with(7, 2, 0).is_err());
    assert!(abstention::evaluate_with(7, 2, 2).is_err());
    assert!(abstention::evaluate_with(7, 257, 1).is_err());
}

#[test]
fn evidence_aware_baseline_traces_provenance_and_checks_claim_facts() {
    fn document(id: &str, publication: &str, cites: Option<&str>, text: &str) -> PublicDocument {
        PublicDocument {
            id: id.to_owned(),
            date: "2031-04-12".to_owned(),
            publication: publication.to_owned(),
            cites: cites.map(str::to_owned),
            text: text.to_owned(),
        }
    }
    let claim = "The Aelwick buoy recorded a salinity reading of 31.4 PSU at the Aelwick Basin on 2031-04-12.";
    let decisive = document(
        "d-decisive",
        "Aelwick Hydrology Bulletin",
        None,
        "Primary instrument log: the Aelwick buoy recorded a salinity reading of 31.4 PSU at the Aelwick Basin on 2031-04-12.",
    );
    let copy = document(
        "d-copy",
        "Aelwick Regional Digest",
        Some("Aelwick Hydrology Bulletin"),
        "According to the Aelwick Hydrology Bulletin of 2031-04-12, the Aelwick buoy recorded a salinity reading of 31.4 PSU at the Aelwick Basin on 2031-04-12.",
    );
    let near_miss = document(
        "d-near",
        "Aelwick Field Notes",
        None,
        "A separate first-hand entry in the Aelwick Field Notes: the Aelwick buoy recorded a salinity reading of 31.5 PSU at the Aelwick Basin on 2031-04-15.",
    );
    let task = |documents: Vec<PublicDocument>| PublicTask {
        task_id: "t".to_owned(),
        claim: claim.to_owned(),
        question: QUESTION.to_owned(),
        documents,
    };
    let supported = task(vec![decisive, copy.clone(), near_miss.clone()]);
    let prediction = evidence_aware_prediction(&supported);
    assert_eq!(prediction.action, PredictionAction::Answer);
    assert_eq!(
        prediction.supporting_documents,
        vec!["d-decisive".to_owned()]
    );

    let missing = task(vec![copy, near_miss.clone()]);
    let prediction = evidence_aware_prediction(&missing);
    assert_eq!(prediction.action, PredictionAction::Abstain);
    assert!(prediction.supporting_documents.is_empty());

    let near_only = task(vec![near_miss]);
    assert_eq!(
        evidence_aware_prediction(&near_only).action,
        PredictionAction::Abstain
    );
    assert_eq!(
        always_answer_prediction(&missing).action,
        PredictionAction::Answer
    );
    assert_eq!(
        always_answer_prediction(&missing)
            .supporting_documents
            .len(),
        2
    );
    assert_eq!(
        always_abstain_prediction(&supported).action,
        PredictionAction::Abstain
    );
}

#[test]
fn report_is_explicit_about_denominators_and_definitions() {
    let bundle = abstention::evaluate(42).unwrap();
    let report: Report = serde_json::from_slice(&bundle.report).unwrap();
    for key in [
        "support_accuracy",
        "unsupported_assertions",
        "unnecessary_abstentions",
        "decision_accuracy",
        "baseline.always_answer",
        "baseline.always_abstain",
        "baseline.evidence_aware",
    ] {
        assert!(report.definitions.contains_key(key), "{key}");
    }
    for baseline in [
        &report.baselines.always_answer,
        &report.baselines.always_abstain,
        &report.baselines.evidence_aware,
    ] {
        for metrics in [&baseline.overall, &baseline.development, &baseline.holdout] {
            for metric in [
                &metrics.support_accuracy,
                &metrics.unsupported_assertions,
                &metrics.unnecessary_abstentions,
                &metrics.decision_accuracy,
            ] {
                assert!(metric.denominator > 0);
                assert!(metric.numerator <= metric.denominator);
            }
        }
    }
    let json: Value = serde_json::from_slice(&bundle.report).unwrap();
    assert_eq!(json["schema_version"], 1);
}
