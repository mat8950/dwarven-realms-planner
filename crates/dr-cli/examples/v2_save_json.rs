//! Dumps an oath-generation save as plain JSON (property names without their index suffix):
//! `cargo run --release --example v2_save_json -- <save.sav> > save.json`.

fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).ok_or_else(|| anyhow::anyhow!("usage: v2_save_json <save.sav>"))?;
    let json = dr_core::v2::save::load_json(path.as_ref())?;
    println!("{}", serde_json::to_string_pretty(&json)?);
    Ok(())
}
