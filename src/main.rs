use std::{
    env,
    error::Error,
    fs,
    io::{self, Write},
    path::Path,
};
use synth_evidence::{
    Scenario, fixtures::baseline_fixtures, generate, verify::evaluate,
};

fn main() -> Result<(), Box<dyn Error>> {
    const USAGE: &str =
        "usage: synth-evidence <copies|independent> <seed> <new-directory> | synth-evidence report";
    let args: Vec<_> = env::args_os().skip(1).collect();
    if args.len() == 1 && args[0].to_str() == Some("report") {
        let fixtures = baseline_fixtures().map_err(|error| format!("invalid fixture: {error}"))?;
        let report = evaluate(&fixtures)
            .map_err(|error| format!("cannot evaluate baseline fixtures: {error:?}"))?;
        println!("{report}");
        return Ok(());
    }
    let [mode, seed, output] = args.as_slice() else {
        return Err(USAGE.into());
    };
    let scenario = match mode.to_str() {
        Some("copies") => Scenario::Copies,
        Some("independent") => Scenario::Independent,
        _ => return Err(USAGE.into()),
    };
    let bundle = generate(scenario, seed.to_str().ok_or(USAGE)?.parse()?)
        .map_err(|e| format!("invalid citation graph: {e:?}"))?;
    write_packet(
        Path::new(output),
        [
            ("reader.json", &bundle.reader),
            ("answer.json", &bundle.answer),
            ("manifest.json", &bundle.manifest),
        ],
    )?;
    Ok(())
}

fn write_packet(dir: &Path, files: [(&str, &[u8]); 3]) -> io::Result<()> {
    write_packet_with_hook(dir, files, |_| {})
}

fn write_packet_with_hook(
    dir: &Path,
    files: [(&str, &[u8]); 3],
    mut after_write: impl FnMut(usize),
) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    #[cfg(not(unix))]
    let builder = &mut builder;
    builder.create(dir)?;
    for (index, (name, bytes)) in files.into_iter().enumerate() {
        let result = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(dir.join(name))
            .and_then(|mut file| file.write_all(bytes));
        if let Err(error) = result {
            return Err(io::Error::new(
                error.kind(),
                format!(
                    "{error}; incomplete packet may remain at {}; use a fresh directory",
                    dir.display()
                ),
            ));
        }
        after_write(index);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILES: [(&str, &[u8]); 3] = [
        ("reader.json", b"reader"),
        ("answer.json", b"answer"),
        ("manifest.json", b"manifest"),
    ];

    #[test]
    fn failed_write_preserves_partial_packet_and_existing_packets() {
        let base = tempfile::tempdir().unwrap();
        let dir = base.path().join("partial");
        let mut invalid = FILES;
        invalid[2].0 = "missing/manifest.json";
        let error = write_packet(&dir, invalid).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
        assert!(error.to_string().contains("incomplete packet may remain"));
        assert_eq!(fs::read(dir.join("reader.json")).unwrap(), b"reader");
        assert_eq!(fs::read(dir.join("answer.json")).unwrap(), b"answer");
        assert_eq!(
            write_packet(&dir, FILES).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        let fresh = base.path().join("fresh");
        write_packet(&fresh, FILES).unwrap();
        assert_eq!(
            write_packet(&fresh, FILES).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        for (name, bytes) in FILES {
            assert_eq!(fs::read(fresh.join(name)).unwrap(), bytes);
        }
    }

    #[test]
    fn replacement_directory_and_existing_file_survive_failed_write() {
        let base = tempfile::tempdir().unwrap();
        let dir = base.path().join("packet");
        let moved = base.path().join("original");
        let error = write_packet_with_hook(&dir, FILES, |index| {
            if index == 0 {
                fs::rename(&dir, &moved).unwrap();
                fs::create_dir(&dir).unwrap();
                fs::write(dir.join("answer.json"), b"existing").unwrap();
                fs::write(dir.join("unrelated.txt"), b"keep").unwrap();
            }
        })
        .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(dir.join("answer.json")).unwrap(), b"existing");
        assert_eq!(fs::read(dir.join("unrelated.txt")).unwrap(), b"keep");
        assert_eq!(fs::read(moved.join("reader.json")).unwrap(), b"reader");
    }
}
