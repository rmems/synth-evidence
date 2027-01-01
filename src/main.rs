use std::{env, error::Error, fs, io, path::Path};
use synth_evidence::{Scenario, generate};

fn main() -> Result<(), Box<dyn Error>> {
    const USAGE: &str = "usage: synth-evidence <copies|independent> <seed> <new-directory>";
    let args: Vec<_> = env::args_os().skip(1).collect();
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
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(dir)?;
    for (name, bytes) in files {
        if let Err(error) = fs::write(dir.join(name), bytes) {
            return match fs::remove_dir_all(dir) {
                Ok(()) => Err(error),
                Err(cleanup) => Err(io::Error::new(
                    error.kind(),
                    format!(
                        "{error}; could not remove incomplete packet at {}: {cleanup}",
                        dir.display()
                    ),
                )),
            };
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_write_allows_retry_and_existing_packet_is_preserved() {
        let base = tempfile::tempdir().unwrap();
        let dir = base.path().join("packet");
        let files: [(&str, &[u8]); 3] = [
            ("reader.json", b"reader"),
            ("answer.json", b"answer"),
            ("manifest.json", b"manifest"),
        ];
        let mut invalid_files = files;
        invalid_files[2].0 = "missing/manifest.json";

        assert_eq!(
            write_packet(&dir, invalid_files).unwrap_err().kind(),
            io::ErrorKind::NotFound
        );
        assert!(!dir.exists());

        write_packet(&dir, files).unwrap();
        assert_eq!(
            write_packet(&dir, invalid_files).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        for (name, bytes) in files {
            assert_eq!(fs::read(dir.join(name)).unwrap(), bytes);
        }
    }
}
