//! Saves a game picture as PNG, or any other file as it is, to look at it:
//! `cargo run -p tracker-art --example extract -- <LocalExile>/Client <path in the game> <out>`
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [client, path, out] = args.as_slice() else {
        return Err("usage: extract <client> <path> <out>".into());
    };
    let bytes = tracker_art::Bundles::open(client.as_ref())?.read(path)?.ok_or("the game has no such file")?;
    if path.to_lowercase().ends_with(".dds") {
        tracker_art::decode_dds(&bytes)?.save(out)?;
    } else {
        std::fs::write(out, bytes)?;
    }
    Ok(())
}
