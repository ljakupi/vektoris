//! Writes the shot JSON Schema to `docs/schema/shot.schema.json`.
//!
//! Run with `cargo run -p vektoris-schema --example export_schema`.

use std::path::Path;

fn main() -> std::io::Result<()> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/schema/shot.schema.json");
    std::fs::write(&path, vektoris_schema::shot_json_schema_string())?;
    // An example binary may report where it wrote the file.
    #[expect(clippy::print_stdout, reason = "example binary")]
    {
        println!("wrote {}", path.display());
    }
    Ok(())
}
