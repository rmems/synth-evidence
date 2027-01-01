use std::{env, error::Error, fs, io, path::Path};
use synth_evidence::{Bundle, PairedBundle, Scenario, correction_pair, generate};

fn main() -> Result<(), Box<dyn Error>> {
    const USAGE: &str = "usage:\n  synth-evidence <copies|independent> <seed> <new-directory>\n  synth-evidence correction <before-date> <after-date> <new-directory>";
    let args: Vec<_> = env::args_os().skip(1).collect();
    match args.as_slice() {
        [mode, seed, output] => {
            let scenario = match mode.to_str() {
                Some("copies") => Scenario::Copies,
                Some("independent") => Scenario::Independent,
                _ => return Err(USAGE.into()),
            };
            let bundle = generate(scenario, seed.to_str().ok_or(USAGE)?.parse()?)
                .map_err(|e| format!("invalid citation graph: {e:?}"))?;
            write_packet(Path::new(output), packet_files(&bundle))?;
            Ok(())
        }
        [mode, before, after, output] if mode.to_str() == Some("correction") => {
            let before = before.to_str().ok_or(USAGE)?;
            let after = after.to_str().ok_or(USAGE)?;
            let pair = correction_pair(before, after)
                .map_err(|e| format!("invalid correction packet: {e:?}"))?;
            write_pair(Path::new(output), &pair)?;
            Ok(())
        }
        _ => Err(USAGE.into()),
    }
}

fn packet_files(bundle: &Bundle) -> [(&'static str, &[u8]); 3] {
    [
        ("reader.json", &bundle.reader),
        ("answer.json", &bundle.answer),
        ("manifest.json", &bundle.manifest),
    ]
}

fn write_pair(dir: &Path, pair: &PairedBundle) -> io::Result<()> {
    create_private_dir(dir)?;
    let result = write_packet(&dir.join("before"), packet_files(&pair.before))
        .and_then(|()| write_packet(&dir.join("after"), packet_files(&pair.after)));
    match result {
        Ok(()) => Ok(()),
        Err(error) => match fs::remove_dir_all(dir) {
            Ok(()) => Err(error),
            Err(cleanup) => Err(io::Error::new(
                error.kind(),
                format!(
                    "{error}; could not remove incomplete pair at {}: {cleanup}",
                    dir.display()
                ),
            )),
        },
    }
}

fn create_private_dir(dir: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(dir)
}

fn write_packet(dir: &Path, files: [(&str, &[u8]); 3]) -> io::Result<()> {
    create_private_dir(dir)?;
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
