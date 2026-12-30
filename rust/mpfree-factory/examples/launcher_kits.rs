//! Render the synth kits for a standalone player trial without a USB image.
use std::fs::OpenOptions;
use std::io::Write;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let Some(path) = args.next().filter(|_| args.next().is_none()) else {
        return Err("usage: launcher_kits NEW_FILE".into());
    };
    let data = mpfree_factory::drums::kits_file();
    let kits = mpfree_factory::kitfile::parse_kits(&data)?;
    if kits.is_empty() || kits.iter().any(|(_, hits)| hits.is_empty()) {
        return Err("empty factory kit set or missing sounds".into());
    }
    let mut output = OpenOptions::new().write(true).create_new(true).open(path)?;
    output.write_all(&data)?;
    println!("Wrote {} kits ({} bytes)", kits.len(), data.len());
    Ok(())
}
