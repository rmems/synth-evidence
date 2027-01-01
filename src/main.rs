use std::{env, error::Error, fs, path::Path};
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
    let dir = Path::new(output);
    fs::create_dir(dir)?;
    fs::write(dir.join("reader.json"), bundle.reader)?;
    fs::write(dir.join("answer.json"), bundle.answer)?;
    fs::write(dir.join("manifest.json"), bundle.manifest)?;
    Ok(())
}
