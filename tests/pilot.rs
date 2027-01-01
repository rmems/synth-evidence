use serde_json::Value;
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
    let base = std::env::temp_dir().join(format!("synth-evidence-{}", std::process::id()));
    fs::create_dir(&base).unwrap();
    for (mode, count, last_root) in [("copies", 1, "src-01"), ("independent", 2, "src-03")] {
        let run = |suffix: &str| {
            let dir = base.join(format!("{mode}-{suffix}"));
            assert!(
                Command::new(env!("CARGO_BIN_EXE_synth-evidence"))
                    .args([mode, "43"])
                    .arg(&dir)
                    .status()
                    .unwrap()
                    .success()
            );
            ["reader.json", "answer.json", "manifest.json"]
                .map(|name| fs::read(dir.join(name)).unwrap())
        };
        let files = run("first");
        assert_eq!(files, run("second"));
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
        assert_eq!(answer["observations"], count);
        assert_eq!(answer["roots"]["src-03"], last_root);
        assert_eq!(answer["roots"]["src-02"], "src-01");
        assert_eq!(
            answer["document_ids"],
            serde_json::json!(["src-02", "src-03", "src-01"])
        );
        assert_eq!(reader.as_object().unwrap().len(), 3);
        assert!(reader["claim"].as_str().unwrap().contains("Lake Nera"));
        assert!(reader["question"].is_string());
        let docs = reader["documents"].as_array().unwrap();
        assert_eq!(docs.len(), 3);
        for (doc, day) in docs.iter().zip([13, 14, 12]) {
            assert_eq!(doc.as_object().unwrap().len(), 3);
            assert_eq!(doc["date"], format!("2031-04-{day}"));
            assert!(doc["publication"].is_string());
            assert!(doc["text"].is_string());
        }
        assert!(
            docs[0]["text"]
                .as_str()
                .unwrap()
                .contains("Larch Point Observatory Bulletin")
        );
        let clue = if count == 1 {
            "Valley Sky Newsletter"
        } else {
            "pier camera"
        };
        assert!(docs[1]["text"].as_str().unwrap().contains(clue));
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
    fs::remove_dir_all(base).unwrap();
}
