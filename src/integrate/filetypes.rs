//! Dateitypen anmelden. Liboject trägt sich nur als Möglichkeit ein, die Auswahl trifft der Benutzer in Windows.

use super::{status, Status};
use crate::error::{PortableError, Result};
use crate::programs::Program;
use crate::sys::wide;
use frameject::i18n::{t, tf};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::UI::Shell::{SHChangeNotify, ShellExecuteW, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

/// Zweig unter HKCU, in den Tests ein eigener.
const BASE: &str = "Software";
const NAME: &str = "Liboject";

pub const TYPES: [(Program, &[&str]); 4] = [
    (Program::Writer, &["odt", "doc", "docx", "docm", "dot", "dotx", "dotm"]),
    (Program::Calc, &["ods", "xls", "xlsx", "xlsm", "xlsb", "xlt", "xltx", "xltm"]),
    (Program::Impress, &["odp", "otp", "ppt", "pptx", "pptm", "pps", "ppsx", "pot", "potx", "potm"]),
    (Program::Draw, &["odg", "fodg", "otg"]),
];

// -- Registry

fn check(code: u32) -> Result<()> {
    if code == ERROR_SUCCESS { Ok(()) } else { Err(PortableError(std::io::Error::from_raw_os_error(code as i32).to_string())) }
}

/// Löschen, was nicht da ist, gilt als erledigt.
fn check_gone(code: u32) -> Result<()> {
    if code == ERROR_FILE_NOT_FOUND { Ok(()) } else { check(code) }
}

fn write(key: &str, name: &str, value: &str) -> Result<()> {
    let (key, name, value) = (wide(key), wide(name), wide(value));
    // SAFETY: alle Texte enden mit null, die Länge zählt die Null mit.
    check(unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), REG_SZ, value.as_ptr().cast(), (value.len() * 2) as u32) })
}

fn read(key: &str, name: &str) -> Option<String> {
    let (key, name) = (wide(key), wide(name));
    let mut buf = [0u16; 2048];
    let mut len = std::mem::size_of_val(&buf) as u32;
    // SAFETY: `len` ist die Größe des Puffers in Bytes.
    let code = unsafe { RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, null_mut(), buf.as_mut_ptr().cast(), &mut len) };
    (code == ERROR_SUCCESS).then(|| String::from_utf16_lossy(&buf[..(len as usize / 2).saturating_sub(1)]))
}

fn delete_value(key: &str, name: &str) -> Result<()> {
    let (key, name) = (wide(key), wide(name));
    // SAFETY: Texte enden mit null.
    check_gone(unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()) })
}

fn delete_tree(key: &str) -> Result<()> {
    let key = wide(key);
    // SAFETY: Text endet mit null.
    check_gone(unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, key.as_ptr()) })
}

/// Entfernt einen Schlüssel nur, wenn nichts darin steht.
fn delete_if_empty(key: &str) {
    let path = wide(key);
    let (mut h, mut keys, mut values) = (null_mut(), 0u32, 0u32);
    // SAFETY: gültige Ausgabezeiger, das Handle wird geschlossen.
    unsafe {
        if RegOpenKeyExW(HKEY_CURRENT_USER, path.as_ptr(), 0, KEY_READ, &mut h) != ERROR_SUCCESS {
            return;
        }
        let code = RegQueryInfoKeyW(h, null_mut(), null_mut(), null(), &mut keys, null_mut(), null_mut(), &mut values, null_mut(), null_mut(), null_mut(), null_mut());
        RegCloseKey(h);
        if code == ERROR_SUCCESS && keys == 0 && values == 0 {
            RegDeleteKeyW(HKEY_CURRENT_USER, path.as_ptr());
        }
    }
}

// -- Eintragen

fn all_types() -> impl Iterator<Item = (Program, &'static str)> {
    TYPES.into_iter().flat_map(|(p, all)| all.iter().map(move |e| (p, *e)))
}

fn soffice(root: &Path) -> PathBuf {
    crate::install::app_dir(root).join("program").join("soffice.exe")
}

fn command(root: &Path) -> String {
    format!("\"{}\" -o \"%1\"", soffice(root).display())
}

fn register(base: &str, root: &Path) -> Result<()> {
    let capabilities = format!(r"{base}\{NAME}\Capabilities");
    write(&capabilities, "ApplicationName", "LibreOffice (Liboject)")?;
    write(&capabilities, "ApplicationDescription", t("Portables LibreOffice in diesem Ordner", "Portable LibreOffice in this folder"))?;
    for (program, ext) in all_types() {
        let id = format!("{NAME}.{ext}");
        let class = format!(r"{base}\Classes\{id}");
        write(&class, "", &tf("{}-Datei (LibreOffice)", "{} file (LibreOffice)", &[&ext.to_uppercase()]))?;
        write(&format!(r"{class}\DefaultIcon"), "", &format!("\"{}\",0", program.exe(root).display()))?;
        write(&format!(r"{class}\shell\open\command"), "", &command(root))?;
        // Nur eine Möglichkeit mehr in "Öffnen mit", die Vorgabe des Benutzers bleibt
        write(&format!(r"{base}\Classes\.{ext}\OpenWithProgids"), &id, "")?;
        write(&format!(r"{capabilities}\FileAssociations"), &format!(".{ext}"), &id)?;
    }
    write(&format!(r"{base}\RegisteredApplications"), NAME, &capabilities)
}

fn unregister(base: &str) -> Result<()> {
    delete_value(&format!(r"{base}\RegisteredApplications"), NAME)?;
    for (_, ext) in all_types() {
        let id = format!("{NAME}.{ext}");
        delete_tree(&format!(r"{base}\Classes\{id}"))?;
        let key = format!(r"{base}\Classes\.{ext}");
        delete_value(&format!(r"{key}\OpenWithProgids"), &id)?;
        delete_if_empty(&format!(r"{key}\OpenWithProgids"));
        delete_if_empty(&key);
    }
    delete_tree(&format!(r"{base}\{NAME}"))
}

fn state_in(base: &str, root: &Path) -> Status {
    let found = read(&format!(r"{base}\Classes\{NAME}.docx\shell\open\command"), "");
    let target = found.as_deref().and_then(|c| c.split('"').nth(1)).map(PathBuf::from);
    status(target.as_deref(), &soffice(root))
}

/// Der Explorer liest Symbole und Zuordnungen sonst erst nach der nächsten Anmeldung neu.
fn tell_windows() {
    // SAFETY: ohne Pfade, nur die Nachricht.
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, null(), null()) };
}

pub fn state(root: &Path) -> Status {
    state_in(BASE, root)
}

pub fn set(root: &Path, on: bool) -> Result<()> {
    let result = if on { register(BASE, root) } else { unregister(BASE) };
    tell_windows();
    result
}

/// Öffnet die Standard-Apps von Windows bei diesem Programm.
pub fn open_windows_settings() {
    let url = wide(&format!("ms-settings:defaultapps?registeredAppUser={NAME}"));
    // SAFETY: Text endet mit null, alles andere ist nicht nötig.
    unsafe { ShellExecuteW(null_mut(), null(), url.as_ptr(), null(), null(), SW_SHOWNORMAL) };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::testdir;

    /// Alle Schlüssel und Werte unter `key`, für den Vergleich vorher und nachher.
    fn dump(key: &str) -> String {
        let out = std::process::Command::new("reg").args(["query", &format!(r"HKCU\{key}"), "/s"]).output().unwrap();
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    #[test]
    fn anmelden_und_restlos_abmelden() {
        let base = r"Software\LibojectTest";
        delete_tree(base).unwrap();
        // Das gab es schon vorher
        write(&format!(r"{base}\Classes\.docx\OpenWithProgids"), "Word.Document.12", "").unwrap();
        write(&format!(r"{base}\Classes\.docx"), "", "Word.Document.12").unwrap();
        write(&format!(r"{base}\RegisteredApplications"), "Anderes", "x").unwrap();
        let before = dump(base);
        let dir = testdir("dateitypen");
        let root = dir.join("Größe ä");
        std::fs::create_dir_all(root.join("App/program")).unwrap();
        std::fs::write(soffice(&root), "x").unwrap();
        assert_eq!(state_in(base, &root), Status::Off);
        register(base, &root).unwrap();
        assert_eq!(state_in(base, &root), Status::On);
        let get = |k: &str, n: &str| read(&format!(r"{base}\{k}"), n).unwrap();
        assert_eq!(get(r"Classes\Liboject.xlsx\shell\open\command", ""), format!("\"{}\" -o \"%1\"", soffice(&root).display()));
        assert_eq!(get("RegisteredApplications", "Liboject"), format!(r"{base}\Liboject\Capabilities"));
        assert_eq!(get(r"Liboject\Capabilities\FileAssociations", ".odp"), "Liboject.odp");
        assert_eq!(get(r"Classes\.docx", ""), "Word.Document.12", "die Vorgabe bleibt");
        // Verschoben, dann nachgezogen
        let moved = dir.join("neu");
        std::fs::rename(&root, &moved).unwrap();
        assert_eq!(state_in(base, &moved), Status::Moved);
        register(base, &moved).unwrap();
        assert_eq!(state_in(base, &moved), Status::On);
        unregister(base).unwrap();
        assert_eq!(dump(base), before);
        unregister(base).unwrap();
        delete_tree(base).unwrap();
        assert_eq!(all_types().count(), 28);
    }
}
