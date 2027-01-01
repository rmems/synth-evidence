use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs, process::Command};
use synth_evidence::{GraphError, resolve_sources};

#[test]
fn malformed_graphs_fail() {
    assert_eq!(
        resolve_sources(&[("a", None), ("a", Some("b"))]),
        Err(GraphError::Duplicate("a".into()))
    );
    assert_eq!(
        resolve_sources(&[("a", Some("b"))]),
        Err(GraphError::Dangling("b".into()))
    );
    assert_eq!(
        resolve_sources(&[("a", Some("b")), ("b", Some("a"))]),
        Err(GraphError::Cycle("a".into()))
    );
    assert_eq!(
        resolve_sources(&[("a", Some("a"))]),
        Err(GraphError::Cycle("a".into()))
    );
}

#[test]
fn cli_replays_and_separates_answers() {
    let base = tempfile::tempdir().unwrap();
    for (mode, count, last_root) in [("copies", 1, "src-01"), ("independent", 2, "src-03")] {
        let run = |seed: &str, suffix: &str| {
            let dir = base.path().join(format!("{mode}-{suffix}"));
            assert!(
                Command::new(env!("CARGO_BIN_EXE_synth-evidence"))
                    .args([mode, seed])
                    .arg(&dir)
                    .status()
                    .unwrap()
                    .success()
            );
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                assert_eq!(fs::metadata(&dir).unwrap().permissions().mode() & 0o077, 0);
            }
            ["reader.json", "answer.json", "manifest.json"]
                .map(|name| fs::read(dir.join(name)).unwrap())
        };
        let files = run("43", "first");
        assert_eq!(files, run("43", "second"));
        let [reader, answer, manifest] = files
            .each_ref()
            .map(|bytes| serde_json::from_slice::<Value>(bytes).unwrap());
        assert_eq!(manifest["schema_version"], 1);
        assert_eq!(manifest["seed"], 43);
        assert_eq!(manifest["scenario"], mode);
        for (name, bytes) in ["reader.json", "answer.json"].iter().zip(&files) {
            assert_eq!(
                manifest["sha256"][*name],
                format!("{:x}", Sha256::digest(bytes))
            );
        }
        let expected_roots = json!({
            "src-01": "src-01",
            "src-02": "src-01",
            "src-03": last_root,
        });
        assert_eq!(answer["observations"], count);
        assert_eq!(answer["roots"], expected_roots);
        assert_eq!(reader.as_object().unwrap().len(), 3);
        assert!(reader["claim"].as_str().unwrap().contains("Lake Nera"));
        assert!(reader["question"].is_string());
        let docs = reader["documents"].as_array().unwrap();
        let ids_by_date = [
            ("2031-04-12", "src-01"),
            ("2031-04-13", "src-02"),
            ("2031-04-14", "src-03"),
        ];
        let assert_document_mapping = |docs: &[Value], ids: &Value| {
            assert_eq!(docs.len(), ids_by_date.len());
            let mut dates = Vec::new();
            let expected_ids: Vec<_> = docs
                .iter()
                .map(|doc| {
                    assert_eq!(doc.as_object().unwrap().len(), 3);
                    assert!(doc["publication"].is_string());
                    assert!(doc["text"].is_string());
                    let date = doc["date"].as_str().unwrap();
                    dates.push(date);
                    ids_by_date
                        .iter()
                        .find(|(expected, _)| *expected == date)
                        .unwrap()
                        .1
                })
                .collect();
            dates.sort_unstable();
            assert_eq!(dates, ids_by_date.map(|(date, _)| date));
            assert_eq!(*ids, json!(expected_ids));
        };
        assert_document_mapping(docs, &answer["document_ids"]);

        let find_document = |date| docs.iter().find(|doc| doc["date"] == date).unwrap();
        assert!(
            find_document("2031-04-13")["text"]
                .as_str()
                .unwrap()
                .contains("Larch Point Observatory Bulletin")
        );
        let clue = if count == 1 {
            "Valley Sky Newsletter"
        } else {
            "pier camera"
        };
        assert!(
            find_document("2031-04-14")["text"]
                .as_str()
                .unwrap()
                .contains(clue)
        );

        let [other_reader, other_answer, other_manifest] = run("44", "different-seed")
            .each_ref()
            .map(|bytes| serde_json::from_slice::<Value>(bytes).unwrap());
        assert_eq!(other_manifest["seed"], 44);
        let other_docs = other_reader["documents"].as_array().unwrap();
        assert_ne!(other_docs, docs);
        assert_document_mapping(other_docs, &other_answer["document_ids"]);
        assert_eq!(other_answer["roots"], expected_roots);
        assert_eq!(other_answer["observations"], count);
        for doc in other_docs {
            assert_eq!(doc, find_document(doc["date"].as_str().unwrap()));
        }

        let visible = reader.to_string();
        for private in [
            "src-",
            "roots",
            "document_ids",
            "independent",
            "copies",
            "answer",
        ] {
            assert!(!visible.contains(private));
        }
    }
}

#[test]
fn cli_covers_all_six_document_orderings() {
    let base = tempfile::tempdir().unwrap();
    let dates = ["2031-04-12", "2031-04-13", "2031-04-14"];
    let ids = ["src-01", "src-02", "src-03"];
    let orders = [
        [0, 1, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
        [0, 2, 1],
        [1, 0, 2],
    ];
    for mode in ["copies", "independent"] {
        for (seed, order) in orders.iter().enumerate() {
            let dir = base.path().join(format!("{mode}-{seed}"));
            assert!(
                Command::new(env!("CARGO_BIN_EXE_synth-evidence"))
                    .arg(mode)
                    .arg(seed.to_string())
                    .arg(&dir)
                    .status()
                    .unwrap()
                    .success()
            );
            let reader: Value =
                serde_json::from_slice(&fs::read(dir.join("reader.json")).unwrap()).unwrap();
            let answer: Value =
                serde_json::from_slice(&fs::read(dir.join("answer.json")).unwrap()).unwrap();
            let actual: Vec<_> = reader["documents"]
                .as_array()
                .unwrap()
                .iter()
                .map(|doc| doc["date"].as_str().unwrap())
                .collect();
            assert_eq!(actual, order.map(|i| dates[i]), "{mode}, seed {seed}");
            assert_eq!(answer["document_ids"], json!(order.map(|i| ids[i])));
        }
    }
}
