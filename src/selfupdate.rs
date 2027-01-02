//! Liboject aktualisiert sich selbst aus den Ausgaben auf GitHub.
//!
//! Jede Ausgabe trägt `update.json`: Version, Größe und SHA-256 der Zip, signiert mit Ed25519. Installiert wird nur, was dazu passt.
//! Ausgetauscht wird nur die exe, durch Umbenennen: das geht auch, während sie läuft. Die alte liegt solange in `.liboject.update`.

use crate::download::{download, Progress, RemoteFile};
use crate::error::{PortableError, Result};
use crate::net;
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use frameject::i18n::{t, tf};
use serde_json::{json, Value};
use std::fs::{self, File, OpenOptions};
use std::io::Read;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Seite mit allen Ausgaben. Zum Ausprobieren lässt sich beim Bauen eine andere angeben, die Signatur muss trotzdem stimmen.
pub const RELEASES: &str = match option_env!("LIBOJECT_UPDATE_URL") {
    Some(url) => url,
    None => "https://github.com/DarkParad0xum/Liboject/releases",
};
/// Öffentlicher Teil von `keys/update-signing.key`
pub const PUBLIC_KEY: &str = "2ec46abcc5a98d5660ffb24d8f29fe26413227d42f16e2b0dc1f313c1de3f67e";
/// Das Programm in der Zip, hier darf es anders heißen
pub const ENTRY: &str = "Liboject/Liboject.exe";
const WORK: &str = ".liboject.update";
const MAX_INFO: u64 = 64 * 1024;

/// Inhalt von `update.json`.
#[derive(Clone, Debug, PartialEq)]
pub struct Info {
    pub version: String,
    pub size: u64,
    pub sha256: String,
    pub signature: String,
}

/// Nur `1.2.3`: der Text landet in Adressen.
fn numbers(version: &str) -> Option<[u32; 3]> {
    let parts: Vec<&str> = version.split('.').collect();
    let n: Vec<u32> = parts.iter().filter(|p| p.len() < 7 && p.chars().all(|c| c.is_ascii_digit())).filter_map(|p| p.parse().ok()).collect();
    (parts.len() == 3).then(|| n.try_into().ok()).flatten()
}

fn is_newer(version: &str, own: &str) -> bool {
    matches!((numbers(version), numbers(own)), (Some(a), Some(b)) if a > b)
}

pub fn unhex<const N: usize>(text: &str) -> Option<[u8; N]> {
    if text.len() != 2 * N || !text.is_ascii() {
        return None;
    }
    let bytes: Option<Vec<u8>> = (0..N).map(|i| u8::from_str_radix(&text[2 * i..2 * i + 2], 16).ok()).collect();
    bytes?.try_into().ok()
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

impl Info {
    /// Eigene Kennung, damit die Signatur eines anderen Programms hier nie passt.
    fn message(&self) -> String {
        format!("liboject-update-1\n{}\n{}\n{}\n", self.version, self.size, self.sha256)
    }

    pub fn sign(version: &str, size: u64, sha256: &str, key: &SigningKey) -> Info {
        let mut info = Info { version: version.into(), size, sha256: sha256.into(), signature: String::new() };
        info.signature = hex(&key.sign(info.message().as_bytes()).to_bytes());
        info
    }

    pub fn to_json(&self) -> String {
        format!("{:#}\n", json!({"version": self.version, "size": self.size, "sha256": self.sha256, "signature": self.signature}))
    }

    /// Liest `update.json` und nimmt nur an, was mit `key` signiert ist.
    pub fn read(text: &[u8], key: &str) -> Result<Info> {
        let bad = || PortableError(t("Die Angaben zur neuen Version sind nicht gültig signiert. Es wird nichts installiert.", "The details of the new version are not validly signed. Nothing will be installed.").into());
        let v: Value = serde_json::from_slice(text).map_err(|_| bad())?;
        let field = |name: &str| v[name].as_str().map(String::from).ok_or_else(bad);
        let info = Info { version: field("version")?, size: v["size"].as_u64().ok_or_else(bad)?, sha256: field("sha256")?, signature: field("signature")? };
        let key = unhex(key).and_then(|k| VerifyingKey::from_bytes(&k).ok()).ok_or_else(bad)?;
        let signature = Signature::from_bytes(&unhex(&info.signature).ok_or_else(bad)?);
        key.verify_strict(info.message().as_bytes(), &signature).map_err(|_| bad())?;
        if numbers(&info.version).is_none() || unhex::<32>(&info.sha256).is_none() {
            return Err(bad());
        }
        Ok(info)
    }

    pub fn zip_name(&self) -> String {
        format!("liboject-{}-windows-x64-portable.zip", self.version)
    }

    /// Seite dieser Ausgabe mit den Neuerungen
    pub fn page(&self) -> String {
        format!("{RELEASES}/tag/v{}", self.version)
    }
}

/// Neueste Ausgabe, wenn sie neuer ist als diese.
pub fn check() -> Result<Option<Info>> {
    Ok(latest()?.filter(|i| is_newer(&i.version, env!("CARGO_PKG_VERSION"))))
}

/// Neueste Ausgabe auf GitHub. Eine ohne `update.json` zählt nicht.
fn latest() -> Result<Option<Info>> {
    let req = net::Request { user_agent: net::USER_AGENT, headers: &[], timeout_ms: net::QUERY_TIMEOUT_MS };
    let resp = match net::get(&format!("{RELEASES}/latest/download/update.json"), &req) {
        Err(e) if net::http_status(&e) == Some(404) => return Ok(None),
        other => other?,
    };
    let mut text = Vec::new();
    resp.take(MAX_INFO).read_to_end(&mut text)?;
    Info::read(&text, PUBLIC_KEY).map(Some)
}

/// Lässt sich in `root` etwas austauschen?
pub fn writable(root: &Path) -> bool {
    let probe = root.join(format!(".liboject-{}.tmp", std::process::id()));
    let ok = fs::write(&probe, "").is_ok();
    let _ = fs::remove_file(probe);
    ok
}

/// Ein Austausch zur selben Zeit genügt. Endet Liboject mittendrin, gibt Windows die Sperre frei.
struct Lock {
    _file: File,
    work: PathBuf,
}

impl Lock {
    fn take(root: &Path) -> std::io::Result<Lock> {
        let work = root.join(WORK);
        fs::create_dir_all(&work)?;
        let file = OpenOptions::new().write(true).create(true).truncate(true).share_mode(0).open(work.join("sperre"))?;
        Ok(Lock { _file: file, work })
    }

    fn zip(&self) -> PathBuf {
        self.work.join("paket.zip")
    }

    /// Löscht alles vom letzten Mal. `false`: das alte Programm läuft noch.
    fn empty(&self) -> bool {
        ["paket.zip", "neu.exe", "alt.exe"].map(|f| self.work.join(f)).iter().all(|f| !f.exists() || fs::remove_file(f).is_ok())
    }

    fn clear(self) -> bool {
        let (gone, work) = (self.empty(), self.work.clone());
        drop(self);
        gone && (fs::remove_dir_all(&work).is_ok() || !work.exists())
    }

    /// Setzt das Programm aus der geladenen Zip an die Stelle von `exe`. Scheitert es, ist alles wie vorher.
    fn swap(&self, exe: &Path) -> Result<()> {
        let (new, old) = (self.work.join("neu.exe"), self.work.join("alt.exe"));
        let broken = |e: &dyn std::fmt::Display| PortableError(tf("Das neue Paket lässt sich nicht entpacken:\n\n{}", "The new package cannot be unpacked:\n\n{}", &[&e.to_string()]));
        let mut zip = zip::ZipArchive::new(File::open(self.zip())?).map_err(|e| broken(&e))?;
        let mut entry = zip.by_name(ENTRY).map_err(|e| broken(&e))?;
        std::io::copy(&mut entry, &mut File::create(&new)?).map_err(|e| broken(&e))?;
        let fail = |e: std::io::Error| PortableError(tf("Liboject ließ sich nicht austauschen und ist auf dem alten Stand geblieben:\n\n{}", "Liboject could not be replaced and has been left as it was:\n\n{}", &[&e.to_string()]));
        rename(exe, &old).map_err(fail)?;
        rename(&new, exe).map_err(|e| {
            let _ = rename(&old, exe);
            fail(e)
        })
    }
}

/// Ein Virenscanner hält frische Dateien gern kurz fest.
fn rename(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut tries = 0;
    loop {
        match fs::rename(from, to) {
            // Zugriff verweigert, in Benutzung
            Err(e) if tries < 15 && matches!(e.raw_os_error(), Some(5 | 32)) => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(200));
            }
            other => return other,
        }
    }
}

/// Lädt die Ausgabe, prüft sie und tauscht `exe` aus. Danach muss Liboject neu starten.
pub fn install(exe: &Path, info: &Info, on_progress: Progress) -> Result<()> {
    let root = exe.parent().unwrap_or(Path::new("."));
    let lock = Lock::take(root).map_err(|e| match e.raw_os_error() {
        Some(32) => PortableError(t("Ein anderes Fenster von Liboject aktualisiert gerade.", "Another Liboject window is updating right now.").into()),
        _ => e.into(),
    })?;
    if !lock.empty() {
        return Err(PortableError(t("Das letzte Update ist noch nicht aufgeräumt. Bitte alle Fenster von Liboject schließen und neu starten.", "The last update has not been cleaned up yet. Please close all Liboject windows and start again.").into()));
    }
    let file = RemoteFile { url: format!("{RELEASES}/download/v{}/{}", info.version, info.zip_name()), size: info.size, sha256: info.sha256.clone() };
    let result = download(&file, &lock.zip(), on_progress).and_then(|()| lock.swap(exe));
    if result.is_err() {
        lock.clear();
    }
    result
}

/// Räumt beim Start im Hintergrund weg, was vom letzten Austausch übrig ist.
pub fn tidy(root: &Path) {
    if !root.join(WORK).is_dir() {
        return;
    }
    let root = root.to_path_buf();
    std::thread::spawn(move || {
        // Der alte Lauf ist womöglich noch beim Beenden. Gesperrt heißt: ein anderes Fenster tauscht gerade aus.
        for _ in 0..60 {
            if Lock::take(&root).is_ok_and(Lock::clear) {
                return;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::testdir;
    use std::io::Write;

    fn key() -> SigningKey {
        SigningKey::from_bytes(&[7; 32])
    }

    fn public(key: &SigningKey) -> String {
        hex(&key.verifying_key().to_bytes())
    }

    /// Ordner mit einem Programm und einer geladenen Zip, in der `entry` liegt.
    fn ready(name: &str, entry: &str) -> (PathBuf, PathBuf, Lock) {
        let root = testdir(name);
        let exe = root.join("Mein Liboject.exe");
        fs::write(&exe, "alt").unwrap();
        let lock = Lock::take(&root).unwrap();
        let mut zip = zip::ZipWriter::new(File::create(lock.zip()).unwrap());
        zip.start_file(entry, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(b"neu").unwrap();
        zip.finish().unwrap();
        (root, exe, lock)
    }

    #[test]
    fn only_higher_plain_versions_count() {
        assert!(is_newer("1.3.1", "1.2.1") && is_newer("1.10.1", "1.9.9") && is_newer("2.0.0", "1.99.99"));
        for no in ["1.2.1", "1.2.0", "0.9.9", "", "1.3", "1.3.1.1", "1.3.1-beta", "v1.3.1", "1.3.+1", "1.3.1/../x", "99999999.0.0"] {
            assert!(!is_newer(no, "1.2.1"), "{no}");
        }
    }

    #[test]
    fn only_our_signature_counts() {
        let sum = "ab".repeat(32);
        let info = Info::sign("1.3.1", 5, &sum, &key());
        let json = info.to_json();
        assert_eq!(Info::read(json.as_bytes(), &public(&key())).unwrap(), info);
        assert!(Info::read(json.as_bytes(), &public(&SigningKey::from_bytes(&[8; 32]))).is_err(), "fremder Schlüssel");
        for (a, b) in [("1.3.1", "1.3.2"), ("\"size\": 5", "\"size\": 6"), ("abab", "abac"), ("signature", "sig")] {
            assert!(Info::read(json.replacen(a, b, 1).as_bytes(), &public(&key())).is_err(), "{a}");
        }
        for bad in [Info::sign("1.3/../1", 5, &sum, &key()), Info::sign("1.3.1", 5, "abc", &key())] {
            assert!(Info::read(bad.to_json().as_bytes(), &public(&key())).is_err(), "signiert, aber unbrauchbar: {bad:?}");
        }
        assert!(Info::read(b"<html>", &public(&key())).is_err());
    }

    #[test]
    fn built_in_key_is_usable() {
        assert!(VerifyingKey::from_bytes(&unhex(PUBLIC_KEY).unwrap()).is_ok());
    }

    #[test]
    fn replaces_only_the_program() {
        let (root, exe, lock) = ready("self_swap", ENTRY);
        fs::write(root.join("Liboject.json"), "meins").unwrap();
        lock.swap(&exe).unwrap();
        assert_eq!((fs::read_to_string(&exe).unwrap(), fs::read_to_string(root.join("Liboject.json")).unwrap()), ("neu".into(), "meins".into()));
        drop(lock);
        tidy(&root);
        for _ in 0..50 {
            if !root.join(WORK).exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        assert_eq!(fs::read_dir(&root).unwrap().count(), 2);
    }

    #[test]
    fn a_wrong_package_changes_nothing() {
        let (_, exe, lock) = ready("self_wrong", "Liboject/Anders.exe");
        assert!(lock.swap(&exe).unwrap_err().0.contains("entpacken"));
        fs::write(lock.zip(), "<html>").unwrap();
        assert!(lock.swap(&exe).unwrap_err().0.contains("entpacken"));
        assert_eq!(fs::read_to_string(&exe).unwrap(), "alt");
        assert!(lock.clear());
    }

    #[test]
    fn a_locked_program_stays() {
        let (_, exe, lock) = ready("self_locked", ENTRY);
        let held = OpenOptions::new().read(true).share_mode(1).open(&exe).unwrap();
        assert!(lock.swap(&exe).unwrap_err().0.contains("auf dem alten Stand"));
        drop(held);
        assert_eq!(fs::read_to_string(&exe).unwrap(), "alt");
        lock.swap(&exe).unwrap();
        assert_eq!(fs::read_to_string(&exe).unwrap(), "neu", "danach geht es");
    }

    #[test]
    fn a_second_window_keeps_out() {
        let (_, exe, lock) = ready("self_second", ENTRY);
        let info = Info::sign("9.9.9", 1, &"00".repeat(32), &key());
        assert!(install(&exe, &info, &mut |_, _| {}).unwrap_err().0.contains("anderes Fenster"));
        assert!(lock.zip().is_file());
    }

    /// Ein laufendes Programm lässt sich umbenennen. Solange es läuft, bleibt es liegen und hält das nächste Update auf.
    #[test]
    fn a_running_program_is_no_obstacle() {
        let (root, exe, lock) = ready("self_running", ENTRY);
        fs::copy(PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32").join("PING.EXE"), &exe).unwrap();
        let mut child = std::process::Command::new(&exe).args(["-n", "30", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        let result = lock.swap(&exe);
        let cleared = lock.clear();
        let again = install(&exe, &Info::sign("9.9.9", 1, &"00".repeat(32), &key()), &mut |_, _| {});
        child.kill().unwrap();
        child.wait().unwrap();
        result.unwrap();
        assert!(!cleared && again.unwrap_err().0.contains("noch nicht aufgeräumt"));
        assert_eq!(fs::read_to_string(&exe).unwrap(), "neu");
        assert!(Lock::take(&root).unwrap().clear());
    }

    /// Fragt das echte GitHub, mit und ohne neuere Ausgabe ist beides in Ordnung.
    #[test]
    #[ignore]
    fn live_check() {
        println!("{:?}", check().unwrap());
    }

    /// Lädt die neueste Ausgabe wirklich von GitHub und tauscht ein Programm im Testordner aus. Nach jeder Veröffentlichung sinnvoll.
    #[test]
    #[ignore]
    fn live_install() {
        let exe = testdir("self_live").join("Liboject.exe");
        fs::write(&exe, "alt").unwrap();
        let info = latest().unwrap().expect("die neueste Ausgabe hat keine update.json");
        install(&exe, &info, &mut |_, _| {}).unwrap();
        assert!(fs::metadata(&exe).unwrap().len() > 1_000_000);
        println!("{} installiert", info.version);
    }
}
