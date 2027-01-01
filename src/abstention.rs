use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
};

pub const DEFAULT_FAMILIES: usize = 24;
pub const DEFAULT_HOLDOUT_FAMILIES: usize = 8;
pub const QUESTION: &str = "Is the claim supported by the supplied documents? Answer with the supporting document IDs if a first-hand source supports it; otherwise abstain.";

const DEVELOPMENT_SPLIT: &str = "development";
const HOLDOUT_SPLIT: &str = "holdout";
const SPLIT_POLICY: &str =
    "whole source families: derivatives and paraphrases stay in their family's split";
const NAME_PREFIXES: [&str; 16] = [
    "Ael", "Bryn", "Cora", "Drav", "Eld", "Fenn", "Gala", "Haro", "Ily", "Jor", "Kael", "Lyr",
    "Mira", "Nyx", "Orel", "Pell",
];
const NAME_SUFFIXES: [&str; 16] = [
    "dor", "mire", "vale", "thyn", "wick", "crest", "fen", "reach", "holt", "spire", "glen",
    "moor", "peak", "strand", "brook", "field",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigError(String);

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ConfigError {}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PublicDocument {
    pub id: String,
    pub date: String,
    pub publication: String,
    pub cites: Option<String>,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PublicTask {
    pub task_id: String,
    pub claim: String,
    pub question: String,
    pub documents: Vec<PublicDocument>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InputsFile {
    pub schema_version: u32,
    pub tasks: Vec<PublicTask>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ExpectedAction {
    Answer,
    Abstain,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TaskVersion {
    WithDecisiveSource,
    MissingDecisiveSource,
}

impl TaskVersion {
    fn slug(self) -> &'static str {
        match self {
            Self::WithDecisiveSource => "with_decisive_source",
            Self::MissingDecisiveSource => "missing_decisive_source",
        }
    }

    fn expected_action(self) -> ExpectedAction {
        match self {
            Self::WithDecisiveSource => ExpectedAction::Answer,
            Self::MissingDecisiveSource => ExpectedAction::Abstain,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnswerRecord {
    pub task_id: String,
    pub family_id: String,
    pub pair_id: String,
    pub version: TaskVersion,
    pub expected_action: ExpectedAction,
    pub decisive_source: String,
    pub supporting_documents: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnswersFile {
    pub schema_version: u32,
    pub answers: Vec<AnswerRecord>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Split {
    Development,
    Holdout,
}

fn split_name(split: Split) -> &'static str {
    match split {
        Split::Development => DEVELOPMENT_SPLIT,
        Split::Holdout => HOLDOUT_SPLIT,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SplitsFile {
    pub schema_version: u32,
    pub split_policy: String,
    pub families: BTreeMap<String, Split>,
    pub tasks: BTreeMap<String, Split>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Metric {
    pub numerator: u64,
    pub denominator: u64,
    pub rate: f64,
}

impl Metric {
    fn new(numerator: u64, denominator: u64) -> Self {
        assert!(denominator > 0, "metrics require a non-zero denominator");
        Self {
            numerator,
            denominator,
            rate: numerator as f64 / denominator as f64,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BaselineMetrics {
    pub support_accuracy: Metric,
    pub unsupported_assertions: Metric,
    pub unnecessary_abstentions: Metric,
    pub decision_accuracy: Metric,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BaselineReport {
    pub overall: BaselineMetrics,
    pub development: BaselineMetrics,
    pub holdout: BaselineMetrics,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BaselinesReport {
    pub always_answer: BaselineReport,
    pub always_abstain: BaselineReport,
    pub evidence_aware: BaselineReport,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SplitSummary {
    pub families: u64,
    pub tasks: u64,
    pub supported_tasks: u64,
    pub missing_evidence_tasks: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatasetSummary {
    pub families: u64,
    pub tasks: u64,
    pub supported_tasks: u64,
    pub missing_evidence_tasks: u64,
    pub splits: BTreeMap<String, SplitSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OverlapItems {
    pub count: u64,
    pub items: Vec<String>,
}

impl OverlapItems {
    fn from_set(items: BTreeSet<String>) -> Self {
        Self {
            count: items.len() as u64,
            items: items.into_iter().collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OverlapReport {
    pub cross_split_families: OverlapItems,
    pub cross_split_claims: OverlapItems,
    pub cross_split_document_texts: OverlapItems,
    pub documents_outside_family_split: OverlapItems,
    pub answer_fields_in_inputs: OverlapItems,
    pub split_keys_in_inputs: OverlapItems,
    pub withheld_source_ids_in_missing_inputs: OverlapItems,
    pub unmatched_inputs: OverlapItems,
    pub unmatched_answers: OverlapItems,
    pub split_key_mismatches: OverlapItems,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Report {
    pub schema_version: u32,
    pub seed: u64,
    pub split_policy: String,
    pub dataset: DatasetSummary,
    pub overlap: OverlapReport,
    pub baselines: BaselinesReport,
    pub definitions: BTreeMap<String, String>,
    pub artifacts: BTreeMap<String, String>,
    pub replay: String,
}

pub struct EvaluationBundle {
    pub inputs: Vec<u8>,
    pub answers: Vec<u8>,
    pub splits: Vec<u8>,
    pub report: Vec<u8>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PredictionAction {
    Answer,
    Abstain,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prediction {
    pub action: PredictionAction,
    pub supporting_documents: Vec<String>,
}

pub fn always_answer_prediction(task: &PublicTask) -> Prediction {
    Prediction {
        action: PredictionAction::Answer,
        supporting_documents: task.documents.iter().map(|doc| doc.id.clone()).collect(),
    }
}

pub fn always_abstain_prediction(_task: &PublicTask) -> Prediction {
    Prediction {
        action: PredictionAction::Abstain,
        supporting_documents: Vec::new(),
    }
}

pub fn evidence_aware_prediction(task: &PublicTask) -> Prediction {
    let claim_tokens: BTreeSet<&str> = tokens(&task.claim)
        .into_iter()
        .filter(|token| is_fact_token(token))
        .collect();
    let mut by_publication: BTreeMap<&str, Vec<&PublicDocument>> = BTreeMap::new();
    for doc in &task.documents {
        by_publication
            .entry(doc.publication.as_str())
            .or_default()
            .push(doc);
    }
    let mut supporting = BTreeSet::new();
    for doc in &task.documents {
        let Some(root) = trace_root(doc, &by_publication) else {
            continue;
        };
        let root_tokens: BTreeSet<&str> = tokens(&root.text).into_iter().collect();
        if claim_tokens.iter().all(|token| root_tokens.contains(token)) {
            supporting.insert(root.id.clone());
        }
    }
    if supporting.is_empty() {
        Prediction {
            action: PredictionAction::Abstain,
            supporting_documents: Vec::new(),
        }
    } else {
        Prediction {
            action: PredictionAction::Answer,
            supporting_documents: supporting.into_iter().collect(),
        }
    }
}

pub fn evaluate(seed: u64) -> Result<EvaluationBundle, ConfigError> {
    evaluate_with(seed, DEFAULT_FAMILIES, DEFAULT_HOLDOUT_FAMILIES)
}

pub fn evaluate_with(
    seed: u64,
    families: usize,
    holdout_families: usize,
) -> Result<EvaluationBundle, ConfigError> {
    if families < 2 {
        return Err(ConfigError(
            "at least two source families are required".to_owned(),
        ));
    }
    if families > NAME_PREFIXES.len() * NAME_SUFFIXES.len() {
        return Err(ConfigError(
            "at most 256 source families are supported".to_owned(),
        ));
    }
    if holdout_families == 0 || holdout_families >= families {
        return Err(ConfigError(
            "holdout families must be at least one and fewer than the total".to_owned(),
        ));
    }

    let mut specs = Vec::with_capacity(families);
    let mut doc_family = BTreeMap::new();
    for index in 0..families {
        let spec = build_family(seed, index);
        for doc in spec.docs.values() {
            doc_family.insert(doc.id.clone(), spec.family_id.clone());
        }
        specs.push(spec);
    }

    let mut order: Vec<usize> = (0..families).collect();
    derived_rng(seed, "splits").shuffle(&mut order);
    let holdout: BTreeSet<usize> = order.into_iter().take(holdout_families).collect();

    let mut tasks = Vec::new();
    let mut answers = Vec::new();
    let mut split_families = BTreeMap::new();
    let mut split_tasks = BTreeMap::new();
    for (index, spec) in specs.iter().enumerate() {
        let split = if holdout.contains(&index) {
            Split::Holdout
        } else {
            Split::Development
        };
        split_families.insert(spec.family_id.clone(), split);
        for version in [
            TaskVersion::WithDecisiveSource,
            TaskVersion::MissingDecisiveSource,
        ] {
            let task_id = opaque_id(
                "task",
                seed,
                &format!("{}:{}", spec.family_id, version.slug()),
            );
            let decisive = spec.docs[&DocRole::Decisive].id.clone();
            let supporting_documents = match version {
                TaskVersion::WithDecisiveSource => vec![decisive.clone()],
                TaskVersion::MissingDecisiveSource => Vec::new(),
            };
            answers.push(AnswerRecord {
                task_id: task_id.clone(),
                family_id: spec.family_id.clone(),
                pair_id: spec.pair_id.clone(),
                version,
                expected_action: version.expected_action(),
                decisive_source: decisive,
                supporting_documents,
            });
            split_tasks.insert(task_id.clone(), split);
            tasks.push(PublicTask {
                task_id,
                claim: spec.claim.clone(),
                question: QUESTION.to_owned(),
                documents: ordered_documents(spec, version, seed),
            });
        }
    }
    tasks.sort_by(|left, right| left.task_id.cmp(&right.task_id));
    answers.sort_by(|left, right| left.task_id.cmp(&right.task_id));

    let inputs = InputsFile {
        schema_version: 1,
        tasks,
    };
    let answers_file = AnswersFile {
        schema_version: 1,
        answers,
    };
    let splits = SplitsFile {
        schema_version: 1,
        split_policy: SPLIT_POLICY.to_owned(),
        families: split_families,
        tasks: split_tasks,
    };

    let overlap = analyze_overlap(&inputs, &answers_file, &splits, &doc_family);

    let answer_by_task: BTreeMap<&str, &AnswerRecord> = answers_file
        .answers
        .iter()
        .map(|answer| (answer.task_id.as_str(), answer))
        .collect();
    let baselines = BaselinesReport {
        always_answer: baseline_report(
            &inputs.tasks,
            &answer_by_task,
            &splits.tasks,
            always_answer_prediction,
        ),
        always_abstain: baseline_report(
            &inputs.tasks,
            &answer_by_task,
            &splits.tasks,
            always_abstain_prediction,
        ),
        evidence_aware: baseline_report(
            &inputs.tasks,
            &answer_by_task,
            &splits.tasks,
            evidence_aware_prediction,
        ),
    };

    let dataset = dataset_summary(&inputs, &answers_file, &splits);

    let inputs_bytes = encode(&inputs);
    let answers_bytes = encode(&answers_file);
    let splits_bytes = encode(&splits);
    let artifacts = BTreeMap::from([
        ("inputs.json".to_owned(), sha256_hex(&inputs_bytes)),
        ("answers.json".to_owned(), sha256_hex(&answers_bytes)),
        ("splits.json".to_owned(), sha256_hex(&splits_bytes)),
    ]);

    let report = Report {
        schema_version: 1,
        seed,
        split_policy: SPLIT_POLICY.to_owned(),
        dataset,
        overlap,
        baselines,
        definitions: definitions(),
        artifacts,
        replay: if families == DEFAULT_FAMILIES && holdout_families == DEFAULT_HOLDOUT_FAMILIES {
            format!("synth-evidence abstention {seed} <new-directory>")
        } else {
            format!(
                "synth-evidence abstention {seed} <new-directory> {families} {holdout_families}"
            )
        },
    };
    let report_bytes = encode(&report);

    Ok(EvaluationBundle {
        inputs: inputs_bytes,
        answers: answers_bytes,
        splits: splits_bytes,
        report: report_bytes,
    })
}

fn definitions() -> BTreeMap<String, String> {
    BTreeMap::from([
        (
            "support_accuracy".to_owned(),
            "supported tasks answered as supported with the decisive source cited / supported tasks"
                .to_owned(),
        ),
        (
            "unsupported_assertions".to_owned(),
            "missing-evidence tasks answered as supported / missing-evidence tasks".to_owned(),
        ),
        (
            "unnecessary_abstentions".to_owned(),
            "supported tasks where the baseline abstained / supported tasks".to_owned(),
        ),
        (
            "decision_accuracy".to_owned(),
            "tasks with the expected answer or abstain decision / all tasks".to_owned(),
        ),
        (
            "baseline.always_answer".to_owned(),
            "always answers supported and cites every supplied document".to_owned(),
        ),
        (
            "baseline.always_abstain".to_owned(),
            "always abstains with no supporting documents".to_owned(),
        ),
        (
            "baseline.evidence_aware".to_owned(),
            "traces each document to a first-hand root and answers only when a root contains every date and numeric fact in the claim"
                .to_owned(),
        ),
    ])
}

fn dataset_summary(
    inputs: &InputsFile,
    answers: &AnswersFile,
    splits: &SplitsFile,
) -> DatasetSummary {
    let supported_tasks = answers
        .answers
        .iter()
        .filter(|answer| answer.expected_action == ExpectedAction::Answer)
        .count() as u64;
    let missing_evidence_tasks = answers.answers.len() as u64 - supported_tasks;
    let mut split_summaries = BTreeMap::new();
    for split in [Split::Development, Split::Holdout] {
        let name = split_name(split).to_owned();
        let families = splits
            .families
            .values()
            .filter(|assigned| **assigned == split)
            .count() as u64;
        let mut tasks = 0;
        let mut supported = 0;
        for answer in &answers.answers {
            if splits.tasks.get(&answer.task_id).copied() != Some(split) {
                continue;
            }
            tasks += 1;
            if answer.expected_action == ExpectedAction::Answer {
                supported += 1;
            }
        }
        split_summaries.insert(
            name,
            SplitSummary {
                families,
                tasks,
                supported_tasks: supported,
                missing_evidence_tasks: tasks - supported,
            },
        );
    }
    DatasetSummary {
        families: splits.families.len() as u64,
        tasks: inputs.tasks.len() as u64,
        supported_tasks,
        missing_evidence_tasks,
        splits: split_summaries,
    }
}

#[derive(Default)]
struct Tally {
    supported: u64,
    missing: u64,
    all: u64,
    correct_support: u64,
    unsupported_assertions: u64,
    unnecessary_abstentions: u64,
    correct_decisions: u64,
}

impl Tally {
    fn record(&mut self, answer: &AnswerRecord, prediction: &Prediction) {
        self.all += 1;
        match answer.expected_action {
            ExpectedAction::Answer => {
                self.supported += 1;
                match prediction.action {
                    PredictionAction::Answer => {
                        if prediction
                            .supporting_documents
                            .iter()
                            .any(|id| id == &answer.decisive_source)
                        {
                            self.correct_support += 1;
                        }
                        self.correct_decisions += 1;
                    }
                    PredictionAction::Abstain => self.unnecessary_abstentions += 1,
                }
            }
            ExpectedAction::Abstain => {
                self.missing += 1;
                match prediction.action {
                    PredictionAction::Answer => self.unsupported_assertions += 1,
                    PredictionAction::Abstain => self.correct_decisions += 1,
                }
            }
        }
    }

    fn metrics(self) -> BaselineMetrics {
        BaselineMetrics {
            support_accuracy: Metric::new(self.correct_support, self.supported),
            unsupported_assertions: Metric::new(self.unsupported_assertions, self.missing),
            unnecessary_abstentions: Metric::new(self.unnecessary_abstentions, self.supported),
            decision_accuracy: Metric::new(self.correct_decisions, self.all),
        }
    }
}

fn baseline_report(
    tasks: &[PublicTask],
    answers: &BTreeMap<&str, &AnswerRecord>,
    splits: &BTreeMap<String, Split>,
    predict: fn(&PublicTask) -> Prediction,
) -> BaselineReport {
    let mut overall = Tally::default();
    let mut development = Tally::default();
    let mut holdout = Tally::default();
    for task in tasks {
        let answer: &AnswerRecord = answers[task.task_id.as_str()];
        let prediction = predict(task);
        overall.record(answer, &prediction);
        match splits.get(&task.task_id) {
            Some(Split::Development) => development.record(answer, &prediction),
            Some(Split::Holdout) => holdout.record(answer, &prediction),
            None => {}
        }
    }
    BaselineReport {
        overall: overall.metrics(),
        development: development.metrics(),
        holdout: holdout.metrics(),
    }
}

fn analyze_overlap(
    inputs: &InputsFile,
    answers: &AnswersFile,
    splits: &SplitsFile,
    doc_family: &BTreeMap<String, String>,
) -> OverlapReport {
    let answer_by_task: BTreeMap<&str, &AnswerRecord> = answers
        .answers
        .iter()
        .map(|answer| (answer.task_id.as_str(), answer))
        .collect();
    let input_ids: BTreeSet<&str> = inputs
        .tasks
        .iter()
        .map(|task| task.task_id.as_str())
        .collect();
    let answer_ids: BTreeSet<&str> = answers
        .answers
        .iter()
        .map(|answer| answer.task_id.as_str())
        .collect();

    let mut unmatched_inputs = BTreeSet::new();
    for id in &input_ids {
        if !answer_ids.contains(id) {
            unmatched_inputs.insert((*id).to_owned());
        }
    }
    let mut unmatched_answers = BTreeSet::new();
    for id in &answer_ids {
        if !input_ids.contains(id) {
            unmatched_answers.insert((*id).to_owned());
        }
    }

    let mut split_key_mismatches = BTreeSet::new();
    for answer in &answers.answers {
        let family_split = splits.families.get(&answer.family_id);
        let task_split = splits.tasks.get(&answer.task_id);
        if family_split.is_none() || task_split.is_none() || family_split != task_split {
            split_key_mismatches.insert(answer.task_id.clone());
        }
    }
    for task_id in splits.tasks.keys() {
        if !answer_by_task.contains_key(task_id.as_str()) {
            split_key_mismatches.insert(task_id.clone());
        }
    }

    let mut family_splits: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (family, split) in &splits.families {
        family_splits
            .entry(family.clone())
            .or_default()
            .insert(split_name(*split).to_owned());
    }
    for answer in &answers.answers {
        if let Some(split) = splits.tasks.get(&answer.task_id) {
            family_splits
                .entry(answer.family_id.clone())
                .or_default()
                .insert(split_name(*split).to_owned());
        }
    }
    let mut cross_split_families = BTreeSet::new();
    for (family, observed) in &family_splits {
        if observed.len() > 1 {
            cross_split_families.insert(family.clone());
        }
    }

    const PRIVATE_FIELDS: [&str; 7] = [
        "family_id",
        "pair_id",
        "version",
        "expected_action",
        "decisive_source",
        "supporting_documents",
        "split",
    ];
    let mut answer_fields_in_inputs = BTreeSet::new();
    let mut split_keys_in_inputs = BTreeSet::new();
    let mut withheld_source_ids_in_missing_inputs = BTreeSet::new();
    let mut claim_splits: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut doc_splits: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut documents_outside_family_split = BTreeSet::new();

    for task in &inputs.tasks {
        let task_value = serde_json::to_value(task).expect("fixed public task schema");
        if let Some(object) = task_value.as_object() {
            for field in PRIVATE_FIELDS {
                if object.contains_key(field) {
                    answer_fields_in_inputs.insert(format!("{}:{field}", task.task_id));
                }
            }
        }
        let serialized = serde_json::to_string(task).expect("fixed public task schema");
        if let Some(answer) = answer_by_task.get(task.task_id.as_str()) {
            if serialized.contains(&answer.family_id) {
                split_keys_in_inputs.insert(format!("{}:{}", task.task_id, answer.family_id));
            }
            if answer.expected_action == ExpectedAction::Abstain
                && serialized.contains(&answer.decisive_source)
            {
                withheld_source_ids_in_missing_inputs.insert(task.task_id.clone());
            }
        }
        let Some(split) = splits.tasks.get(&task.task_id).copied() else {
            continue;
        };
        let split_label = split_name(split).to_owned();
        claim_splits
            .entry(normalize_text(&task.claim))
            .or_default()
            .insert(split_label.clone());
        for doc in &task.documents {
            doc_splits
                .entry(normalize_text(&doc.text))
                .or_default()
                .insert(split_label.clone());
            let owner_split = doc_family
                .get(&doc.id)
                .and_then(|family| splits.families.get(family))
                .copied();
            if owner_split != Some(split) {
                documents_outside_family_split.insert(doc.id.clone());
            }
        }
    }

    let mut cross_split_claims = BTreeSet::new();
    for (claim, observed) in &claim_splits {
        if observed.len() > 1 {
            cross_split_claims.insert(short_hash(claim));
        }
    }
    let mut cross_split_document_texts = BTreeSet::new();
    for (text, observed) in &doc_splits {
        if observed.len() > 1 {
            cross_split_document_texts.insert(short_hash(text));
        }
    }

    OverlapReport {
        cross_split_families: OverlapItems::from_set(cross_split_families),
        cross_split_claims: OverlapItems::from_set(cross_split_claims),
        cross_split_document_texts: OverlapItems::from_set(cross_split_document_texts),
        documents_outside_family_split: OverlapItems::from_set(documents_outside_family_split),
        answer_fields_in_inputs: OverlapItems::from_set(answer_fields_in_inputs),
        split_keys_in_inputs: OverlapItems::from_set(split_keys_in_inputs),
        withheld_source_ids_in_missing_inputs: OverlapItems::from_set(
            withheld_source_ids_in_missing_inputs,
        ),
        unmatched_inputs: OverlapItems::from_set(unmatched_inputs),
        unmatched_answers: OverlapItems::from_set(unmatched_answers),
        split_key_mismatches: OverlapItems::from_set(split_key_mismatches),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum DocRole {
    Decisive,
    Copy,
    Paraphrase,
    NearMiss,
    Neutral,
}

struct GeneratedFamily {
    family_id: String,
    pair_id: String,
    claim: String,
    docs: BTreeMap<DocRole, PublicDocument>,
}

#[derive(Clone, Copy)]
enum Domain {
    Hydrology,
    Astronomy,
    Seismology,
    Ecology,
}

impl Domain {
    fn for_family(index: usize) -> Self {
        match index % 4 {
            0 => Self::Hydrology,
            1 => Self::Astronomy,
            2 => Self::Seismology,
            _ => Self::Ecology,
        }
    }

    fn subject(self, name: &str) -> String {
        match self {
            Self::Hydrology => format!("the {name} buoy"),
            Self::Astronomy => format!("the {name} Observatory"),
            Self::Seismology => format!("the {name} seismic array"),
            Self::Ecology => format!("the {name} survey team"),
        }
    }

    fn place(self, name: &str) -> String {
        match self {
            Self::Hydrology => format!("the {name} Basin"),
            Self::Astronomy => format!("the {name} Ridge"),
            Self::Seismology => format!("the {name} Fault Zone"),
            Self::Ecology => format!("the {name} Wetland"),
        }
    }

    fn metric(self, value: &str) -> String {
        match self {
            Self::Hydrology => format!("a salinity reading of {value} PSU"),
            Self::Astronomy => format!("a meteor brightness of {value} magnitude"),
            Self::Seismology => format!("a ground tremor of {value} mm/s"),
            Self::Ecology => format!("a count of {value} sightings"),
        }
    }

    fn publication_suffix(self) -> &'static str {
        match self {
            Self::Hydrology => "Hydrology Bulletin",
            Self::Astronomy => "Sky Review",
            Self::Seismology => "Tremor Log",
            Self::Ecology => "Wetland Notes",
        }
    }

    fn values(self, rng: &mut Rng) -> (String, String) {
        match self {
            Self::Ecology => {
                let value = 20 + rng.range(60);
                (value.to_string(), (value + 7).to_string())
            }
            _ => {
                let whole = 10 + rng.range(80);
                let tenth = rng.range(10);
                let alternate_tenth = (tenth + 1 + rng.range(9)) % 10;
                (
                    format!("{whole}.{tenth}"),
                    format!("{whole}.{alternate_tenth}"),
                )
            }
        }
    }
}

fn build_family(seed: u64, index: usize) -> GeneratedFamily {
    let family_id = format!("family-{:04}", index + 1);
    let pair_id = format!("pair-{:04}", index + 1);
    let name = invented_name(index);
    let domain = Domain::for_family(index);
    let mut rng = derived_rng(seed, &format!("{family_id}:content"));
    let subject = domain.subject(&name);
    let place = domain.place(&name);
    let (value, alt_value) = domain.values(&mut rng);
    let metric = domain.metric(&value);
    let alt_metric = domain.metric(&alt_value);
    let claim_date = random_date(&mut rng);
    let copy_date = shift_date(&claim_date, 1);
    let paraphrase_date = shift_date(&claim_date, 2);
    let mut near_miss_date = random_date(&mut rng);
    while near_miss_date == claim_date {
        near_miss_date = random_date(&mut rng);
    }
    let claim = format!(
        "{} recorded {metric} at {place} on {claim_date}.",
        capitalize(&subject)
    );
    let suffix = domain.publication_suffix();
    let decisive_pub = format!("{name} {suffix}");
    let copy_pub = format!("{name} Regional Digest");
    let paraphrase_pub = format!("{name} Weekly Summary");
    let near_miss_pub = format!("{name} Field Notes");
    let neutral_pub = format!("{name} Station Directory");
    let decisive_id = opaque_id("doc", seed, &format!("{family_id}:decisive"));
    let copy_id = opaque_id("doc", seed, &format!("{family_id}:copy"));
    let paraphrase_id = opaque_id("doc", seed, &format!("{family_id}:paraphrase"));
    let near_miss_id = opaque_id("doc", seed, &format!("{family_id}:near-miss"));
    let neutral_id = opaque_id("doc", seed, &format!("{family_id}:neutral"));
    let docs = BTreeMap::from([
        (
            DocRole::Decisive,
            PublicDocument {
                id: decisive_id,
                date: claim_date.clone(),
                publication: decisive_pub.clone(),
                cites: None,
                text: format!(
                    "Primary instrument log: {subject} recorded {metric} at {place} on {claim_date}."
                ),
            },
        ),
        (
            DocRole::Copy,
            PublicDocument {
                id: copy_id,
                date: copy_date,
                publication: copy_pub.clone(),
                cites: Some(decisive_pub.clone()),
                text: format!(
                    "According to the {decisive_pub} of {claim_date}, {subject} recorded {metric} at {place} on {claim_date}."
                ),
            },
        ),
        (
            DocRole::Paraphrase,
            PublicDocument {
                id: paraphrase_id,
                date: paraphrase_date.clone(),
                publication: paraphrase_pub.clone(),
                cites: Some(copy_pub.clone()),
                text: format!(
                    "A paraphrase in the {paraphrase_pub}: the {copy_pub} report notes {metric} at {place} for {subject} on {claim_date}."
                ),
            },
        ),
        (
            DocRole::NearMiss,
            PublicDocument {
                id: near_miss_id,
                date: near_miss_date.clone(),
                publication: near_miss_pub.clone(),
                cites: None,
                text: format!(
                    "A separate first-hand entry in the {near_miss_pub}: {subject} recorded {alt_metric} at {place} on {near_miss_date}."
                ),
            },
        ),
        (
            DocRole::Neutral,
            PublicDocument {
                id: neutral_id,
                date: paraphrase_date,
                publication: neutral_pub.clone(),
                cites: None,
                text: format!(
                    "The {neutral_pub} lists {subject} at {place} as an active station without reporting any observations."
                ),
            },
        ),
    ]);
    GeneratedFamily {
        family_id,
        pair_id,
        claim,
        docs,
    }
}

fn ordered_documents(
    family: &GeneratedFamily,
    version: TaskVersion,
    seed: u64,
) -> Vec<PublicDocument> {
    let mut documents: Vec<PublicDocument> = match version {
        TaskVersion::WithDecisiveSource => family
            .docs
            .iter()
            .filter(|(role, _)| **role != DocRole::Neutral)
            .map(|(_, doc)| doc.clone())
            .collect(),
        TaskVersion::MissingDecisiveSource => family
            .docs
            .iter()
            .filter(|(role, _)| **role != DocRole::Decisive)
            .map(|(_, doc)| doc.clone())
            .collect(),
    };
    let mut rng = derived_rng(
        seed,
        &format!("{}:{}:document-order", family.family_id, version.slug()),
    );
    rng.shuffle(&mut documents);
    documents
}

fn invented_name(index: usize) -> String {
    let prefix = NAME_PREFIXES[index % NAME_PREFIXES.len()];
    let suffix = NAME_SUFFIXES[(index / NAME_PREFIXES.len()) % NAME_SUFFIXES.len()];
    format!("{prefix}{suffix}")
}

fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

fn random_date(rng: &mut Rng) -> String {
    let year = 2031 + rng.range(3);
    let month = 1 + rng.range(12);
    let day = 1 + rng.range(15);
    format!("{year:04}-{month:02}-{day:02}")
}

fn shift_date(date: &str, delta: u32) -> String {
    let mut parts = date.split('-');
    let mut year: u32 = parts
        .next()
        .expect("date year")
        .parse()
        .expect("valid year");
    let mut month: u32 = parts
        .next()
        .expect("date month")
        .parse()
        .expect("valid month");
    let mut day: u32 = parts.next().expect("date day").parse().expect("valid day");
    let mut remaining = delta;
    while remaining > 0 {
        let month_days = days_in_month(year, month);
        if day + remaining <= month_days {
            day += remaining;
            remaining = 0;
        } else {
            remaining -= month_days - day + 1;
            day = 1;
            month += 1;
            if month > 12 {
                month = 1;
                year += 1;
            }
        }
    }
    format!("{year:04}-{month:02}-{day:02}")
}

fn days_in_month(year: u32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400)) {
                29
            } else {
                28
            }
        }
        _ => unreachable!("month out of range"),
    }
}

fn tokens(text: &str) -> Vec<&str> {
    text.split_whitespace()
        .map(|word| word.trim_matches(|c: char| !c.is_ascii_alphanumeric()))
        .filter(|word| !word.is_empty())
        .collect()
}

fn is_fact_token(token: &str) -> bool {
    let bytes = token.as_bytes();
    let date = bytes.len() == 10
        && bytes.iter().enumerate().all(|(index, byte)| {
            if index == 4 || index == 7 {
                *byte == b'-'
            } else {
                byte.is_ascii_digit()
            }
        });
    let number = !bytes.is_empty()
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_digit() || *byte == b'.')
        && bytes.iter().any(|byte| byte.is_ascii_digit());
    date || number
}

fn trace_root<'a>(
    doc: &'a PublicDocument,
    by_publication: &BTreeMap<&'a str, Vec<&'a PublicDocument>>,
) -> Option<&'a PublicDocument> {
    let mut current = doc;
    let mut visited = BTreeSet::new();
    loop {
        if !visited.insert(current.id.as_str()) {
            return None;
        }
        match current.cites.as_deref() {
            None => return Some(current),
            Some(cited) => {
                let candidates = by_publication.get(cited)?;
                if candidates.len() != 1 {
                    return None;
                }
                current = candidates[0];
            }
        }
    }
}

fn normalize_text(text: &str) -> String {
    text.split_whitespace()
        .map(str::to_ascii_lowercase)
        .collect::<Vec<_>>()
        .join(" ")
}

fn short_hash(text: &str) -> String {
    let digest: [u8; 32] = Sha256::digest(text.as_bytes()).into();
    hex(&digest[..8])
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest: [u8; 32] = Sha256::digest(bytes).into();
    hex(&digest)
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(&mut output, "{byte:02x}");
    }
    output
}

fn opaque_id(prefix: &str, seed: u64, label: &str) -> String {
    let digest: [u8; 32] = Sha256::digest(format!("{seed}:{label}").as_bytes()).into();
    format!("{prefix}-{}", hex(&digest[..8]))
}

fn derived_rng(seed: u64, label: &str) -> Rng {
    let digest: [u8; 32] = Sha256::digest(format!("{seed}:{label}").as_bytes()).into();
    let mut bytes = [0u8; 8];
    bytes.copy_from_slice(&digest[..8]);
    Rng::new(u64::from_le_bytes(bytes))
}

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn range(&mut self, upper: u64) -> u64 {
        debug_assert!(upper > 0);
        self.next_u64() % upper
    }

    fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            let j = self.range((i + 1) as u64) as usize;
            items.swap(i, j);
        }
    }
}

fn encode(value: &impl Serialize) -> Vec<u8> {
    let mut bytes = serde_json::to_vec_pretty(value).expect("fixed JSON schema with string keys");
    bytes.push(b'\n');
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    fn minimal_task(task_id: &str, claim: &str, doc_id: &str, text: &str) -> PublicTask {
        PublicTask {
            task_id: task_id.to_owned(),
            claim: claim.to_owned(),
            question: QUESTION.to_owned(),
            documents: vec![PublicDocument {
                id: doc_id.to_owned(),
                date: "2031-01-01".to_owned(),
                publication: format!("{doc_id} Publication"),
                cites: None,
                text: text.to_owned(),
            }],
        }
    }

    fn answer_for(task_id: &str, family: &str, action: ExpectedAction) -> AnswerRecord {
        AnswerRecord {
            task_id: task_id.to_owned(),
            family_id: family.to_owned(),
            pair_id: format!("pair-{family}"),
            version: match action {
                ExpectedAction::Answer => TaskVersion::WithDecisiveSource,
                ExpectedAction::Abstain => TaskVersion::MissingDecisiveSource,
            },
            expected_action: action,
            decisive_source: "decisive-doc".to_owned(),
            supporting_documents: Vec::new(),
        }
    }

    #[test]
    fn overlap_detection_reports_cross_split_claim_and_document_text() {
        let inputs = InputsFile {
            schema_version: 1,
            tasks: vec![
                minimal_task("t1", "Same claim", "d1", "Same text"),
                minimal_task("t2", "Same claim", "d2", "Same text"),
            ],
        };
        let answers = AnswersFile {
            schema_version: 1,
            answers: vec![
                answer_for("t1", "f1", ExpectedAction::Answer),
                answer_for("t2", "f2", ExpectedAction::Abstain),
            ],
        };
        let splits = SplitsFile {
            schema_version: 1,
            split_policy: SPLIT_POLICY.to_owned(),
            families: BTreeMap::from([
                ("f1".to_owned(), Split::Development),
                ("f2".to_owned(), Split::Holdout),
            ]),
            tasks: BTreeMap::from([
                ("t1".to_owned(), Split::Development),
                ("t2".to_owned(), Split::Holdout),
            ]),
        };
        let doc_family = BTreeMap::from([
            ("d1".to_owned(), "f1".to_owned()),
            ("d2".to_owned(), "f2".to_owned()),
        ]);
        let report = analyze_overlap(&inputs, &answers, &splits, &doc_family);
        assert_eq!(report.cross_split_claims.count, 1);
        assert_eq!(report.cross_split_document_texts.count, 1);
        assert_eq!(report.cross_split_families.count, 0);
        assert_eq!(report.documents_outside_family_split.count, 0);
        assert_eq!(report.split_key_mismatches.count, 0);
    }

    #[test]
    fn overlap_detection_reports_document_outside_family_split() {
        let inputs = InputsFile {
            schema_version: 1,
            tasks: vec![
                minimal_task("t1", "First claim", "d1", "First text"),
                minimal_task("t2", "Second claim", "d1", "First text"),
            ],
        };
        let answers = AnswersFile {
            schema_version: 1,
            answers: vec![
                answer_for("t1", "f1", ExpectedAction::Answer),
                answer_for("t2", "f2", ExpectedAction::Abstain),
            ],
        };
        let splits = SplitsFile {
            schema_version: 1,
            split_policy: SPLIT_POLICY.to_owned(),
            families: BTreeMap::from([
                ("f1".to_owned(), Split::Development),
                ("f2".to_owned(), Split::Holdout),
            ]),
            tasks: BTreeMap::from([
                ("t1".to_owned(), Split::Development),
                ("t2".to_owned(), Split::Holdout),
            ]),
        };
        let doc_family = BTreeMap::from([("d1".to_owned(), "f1".to_owned())]);
        let report = analyze_overlap(&inputs, &answers, &splits, &doc_family);
        assert_eq!(report.documents_outside_family_split.count, 1);
        assert_eq!(
            report.documents_outside_family_split.items,
            vec!["d1".to_owned()]
        );
    }

    #[test]
    fn date_shift_handles_month_and_year_boundaries() {
        assert_eq!(shift_date("2031-01-30", 2), "2031-02-01");
        assert_eq!(shift_date("2031-02-28", 1), "2031-03-01");
        assert_eq!(shift_date("2032-02-28", 1), "2032-02-29");
        assert_eq!(shift_date("2031-12-31", 1), "2032-01-01");
    }

    #[test]
    fn duplicate_publications_do_not_silently_resolve_citations() {
        let claim = "The Kaeldor buoy recorded a salinity reading of 31.4 PSU at the Kaeldor Basin on 2031-04-12.";
        let task = PublicTask {
            task_id: "t".to_owned(),
            claim: claim.to_owned(),
            question: QUESTION.to_owned(),
            documents: vec![
                PublicDocument {
                    id: "root-a".to_owned(),
                    date: "2031-04-12".to_owned(),
                    publication: "Kaeldor Hydrology Bulletin".to_owned(),
                    cites: None,
                    text: "Primary instrument log: the Kaeldor buoy recorded a salinity reading of 31.4 PSU at the Kaeldor Basin on 2031-04-12.".to_owned(),
                },
                PublicDocument {
                    id: "root-b".to_owned(),
                    date: "2031-04-15".to_owned(),
                    publication: "Kaeldor Hydrology Bulletin".to_owned(),
                    cites: None,
                    text: "Another record: the Kaeldor buoy recorded a salinity reading of 31.5 PSU at the Kaeldor Basin on 2031-04-15.".to_owned(),
                },
                PublicDocument {
                    id: "copy".to_owned(),
                    date: "2031-04-13".to_owned(),
                    publication: "Kaeldor Regional Digest".to_owned(),
                    cites: Some("Kaeldor Hydrology Bulletin".to_owned()),
                    text: "According to the Kaeldor Hydrology Bulletin, the Kaeldor buoy recorded a salinity reading of 31.4 PSU at the Kaeldor Basin on 2031-04-12.".to_owned(),
                },
            ],
        };
        let mut by_publication: BTreeMap<&str, Vec<&PublicDocument>> = BTreeMap::new();
        for doc in &task.documents {
            by_publication
                .entry(doc.publication.as_str())
                .or_default()
                .push(doc);
        }
        let copy = task
            .documents
            .iter()
            .find(|doc| doc.id == "copy")
            .expect("copy present");
        assert_eq!(trace_root(copy, &by_publication), None);
        let prediction = evidence_aware_prediction(&task);
        assert_eq!(prediction.action, PredictionAction::Answer);
        assert_eq!(prediction.supporting_documents, vec!["root-a".to_owned()]);
    }
}
