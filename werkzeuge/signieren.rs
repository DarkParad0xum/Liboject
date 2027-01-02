//! Werkzeug für `build.ps1`, kommt nicht ins Paket: signiert die Zip einer Ausgabe.
//!
//!     signieren <zip> <version> <schlüssel> <update.json>

use ed25519_dalek::SigningKey;
use liboject::selfupdate::{hex, unhex, Info, ENTRY, PUBLIC_KEY};
use sha2::{Digest, Sha256};

fn text<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

fn sign(zip: &str, version: &str, key: &str, out: &str) -> Result<(), String> {
    let seed = unhex(std::fs::read_to_string(key).map_err(text)?.trim()).ok_or("kein Schlüssel")?;
    let data = std::fs::read(zip).map_err(text)?;
    let info = Info::sign(version, data.len() as u64, &hex(&Sha256::digest(&data)), &SigningKey::from_bytes(&seed));
    // Genau so liest es das Programm, auch der Schlüssel muss zu ihm passen
    Info::read(info.to_json().as_bytes(), PUBLIC_KEY).map_err(text)?;
    if info.zip_name() != std::path::Path::new(zip).file_name().unwrap_or_default().to_string_lossy() {
        return Err(format!("die Zip muss {} heißen", info.zip_name()));
    }
    zip::ZipArchive::new(std::io::Cursor::new(&data)).map_err(text)?.by_name(ENTRY).map_err(|e| format!("{ENTRY}: {e}"))?;
    std::fs::write(out, info.to_json()).map_err(text)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [zip, version, key, out] => sign(zip, version, key, out),
        _ => Err("signieren <zip> <version> <schlüssel> <update.json>".into()),
    };
    if let Err(e) = result {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
