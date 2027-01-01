//! Verknüpfungen auf dem Desktop und im Startmenü.

use super::{status, Status};
use crate::error::{PortableError, Result};
use crate::programs::Program;
use std::path::{Path, PathBuf};
use windows::core::{Interface, HSTRING};
use windows::Win32::Foundation::HWND;
use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, STGM_READ};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_Programs, IShellLinkW, SHGetKnownFolderPath, ShellLink, KF_FLAG_DEFAULT, SLR_NOSEARCH, SLR_NOTRACK, SLR_NOUPDATE, SLR_NO_UI};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    Desktop,
    StartMenu,
}

pub(super) fn win_err(e: windows::core::Error) -> PortableError {
    PortableError(format!("{} (0x{:08X})", e.message(), e.code().0))
}

/// Wo die Verknüpfungen liegen. Der Desktop kann nach OneDrive umgeleitet sein, deshalb fragt das Windows.
fn folder(place: Place) -> Result<PathBuf> {
    let id = match place {
        Place::Desktop => &FOLDERID_Desktop,
        Place::StartMenu => &FOLDERID_Programs,
    };
    // SAFETY: bekannte Kennung, der Text wird kopiert und danach freigegeben.
    let base = unsafe {
        let raw = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).map_err(win_err)?;
        let text = raw.to_string();
        CoTaskMemFree(Some(raw.0.cast()));
        PathBuf::from(text.map_err(|e| PortableError(e.to_string()))?)
    };
    Ok(match place {
        Place::Desktop => base,
        Place::StartMenu => base.join("Liboject"),
    })
}

fn link_path(dir: &Path, p: Program) -> PathBuf {
    dir.join(format!("{} (Liboject).lnk", p.title()))
}

fn start_com() {
    // SAFETY: mehrfach erlaubt, "schon in anderer Betriebsart" stört hier nicht.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
}

/// Was in einer Verknüpfung steht. Das Symbol kommt aus der exe.
pub(super) struct Link<'a> {
    pub exe: &'a Path,
    pub work_dir: Option<&'a Path>,
    pub app_id: Option<String>,
}

fn write_program(file: &Path, p: Program, root: &Path) -> Result<()> {
    write_link(file, &Link { exe: &p.exe(root), work_dir: Some(root), app_id: Some(p.app_id()) })
}

pub(super) fn write_link(file: &Path, to: &Link) -> Result<()> {
    let write = || -> windows::core::Result<()> {
        // SAFETY: COM läuft in diesem Faden, alle Texte leben über die Aufrufe hinaus.
        unsafe {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            link.SetPath(&HSTRING::from(to.exe.as_os_str()))?;
            link.SetRelativePath(&HSTRING::from(file.as_os_str()), 0)?;
            if let Some(dir) = to.work_dir {
                link.SetWorkingDirectory(&HSTRING::from(dir.as_os_str()))?;
            }
            // Mit der Kennung hängt das Fenster später am selben Symbol
            if let Some(id) = &to.app_id {
                let store: IPropertyStore = link.cast()?;
                store.SetValue(&PKEY_AppUserModel_ID, &PROPVARIANT::from(id.as_str()))?;
                store.Commit()?;
            }
            link.cast::<IPersistFile>()?.Save(&HSTRING::from(file.as_os_str()), true)
        }
    };
    start_com();
    write().map_err(win_err)
}

/// Ziel einer vorhandenen Verknüpfung.
pub(super) fn read_link(file: &Path) -> Option<PathBuf> {
    target_of(file, false)
}

/// Wohin ein Doppelklick führt, auch wenn das Ziel umgezogen ist.
#[cfg(test)]
pub(super) fn resolve(file: &Path) -> Option<PathBuf> {
    target_of(file, true)
}

fn target_of(file: &Path, search: bool) -> Option<PathBuf> {
    if !file.is_file() {
        return None;
    }
    start_com();
    let read = || -> windows::core::Result<PathBuf> {
        // SAFETY: wie oben, der Puffer hat Platz für einen langen Pfad.
        unsafe {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            link.cast::<IPersistFile>()?.Load(&HSTRING::from(file.as_os_str()), STGM_READ)?;
            if search {
                link.Resolve(HWND::default(), (SLR_NO_UI.0 | SLR_NOSEARCH.0 | SLR_NOTRACK.0 | SLR_NOUPDATE.0) as u32)?;
            }
            let mut buf = [0u16; 1024];
            link.GetPath(&mut buf, std::ptr::null_mut(), 0)?;
            let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
            Ok(PathBuf::from(String::from_utf16_lossy(&buf[..end])))
        }
    };
    read().ok()
}

fn state_in(dir: &Path, root: &Path) -> Status {
    let of = |p: Program| status(read_link(&link_path(dir, p)).as_deref(), &p.exe(root));
    if Program::ALL.into_iter().any(|p| of(p) == Status::Moved) {
        Status::Moved
    } else if Program::MAIN.into_iter().all(|p| of(p) == Status::On) {
        Status::On
    } else {
        // Einzelne legt auch das Anheften an, das ist noch kein gesetzter Haken
        Status::Off
    }
}

/// Zieht nur vorhandene Verknüpfungen nach.
fn repair_in(dir: &Path, root: &Path) -> Result<()> {
    Program::ALL.into_iter().filter(|p| status(read_link(&link_path(dir, *p)).as_deref(), &p.exe(root)) == Status::Moved).try_for_each(|p| set_one_in(dir, p, root, true))
}

/// Ohne das Programm gibt es auch keine Verknüpfung. Die einer anderen Kopie von Liboject bleiben.
fn set_one_in(dir: &Path, p: Program, root: &Path, on: bool) -> Result<()> {
    let file = link_path(dir, p);
    if on && p.exe(root).is_file() {
        write_program(&file, p, root)?;
    } else if status(read_link(&file).as_deref(), &p.exe(root)) != Status::Off {
        std::fs::remove_file(file)?;
    }
    Ok(())
}

fn set_in(dir: &Path, root: &Path, on: bool) -> Result<()> {
    if on {
        std::fs::create_dir_all(dir)?;
    }
    Program::ALL.into_iter().try_for_each(|p| set_one_in(dir, p, root, on))
}

fn drop_missing_in(dir: &Path, root: &Path) {
    for p in Program::ALL.into_iter().filter(|p| !p.exe(root).is_file()) {
        let file = link_path(dir, p);
        if status(read_link(&file).as_deref(), &p.exe(root)) == Status::On {
            let _ = std::fs::remove_file(file);
        }
    }
}

pub fn drop_missing(place: Place, root: &Path) {
    if let Ok(dir) = folder(place) {
        drop_missing_in(&dir, root);
    }
}

pub fn state(place: Place, root: &Path) -> Status {
    folder(place).map_or(Status::Off, |dir| state_in(&dir, root))
}

pub fn set(place: Place, root: &Path, on: bool) -> Result<()> {
    let dir = folder(place)?;
    set_in(&dir, root, on)?;
    if !on && place == Place::StartMenu {
        // Nur wenn er leer ist
        let _ = std::fs::remove_dir(dir);
    }
    Ok(())
}

pub fn repair(place: Place, root: &Path) -> Result<()> {
    repair_in(&folder(place)?, root)
}

/// Zum Anheften verlangt Windows einen Eintrag im Startmenü.
pub fn ensure_in_start_menu(p: Program, root: &Path) -> Result<()> {
    let dir = folder(Place::StartMenu)?;
    std::fs::create_dir_all(&dir)?;
    write_program(&link_path(&dir, p), p, root)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::testdir;

    fn root(base: &Path, name: &str) -> PathBuf {
        let root = base.join(name);
        std::fs::create_dir_all(root.join("App/program")).unwrap();
        for p in Program::ALL {
            std::fs::write(p.exe(&root), "x").unwrap();
        }
        root
    }

    #[test]
    fn anlegen_nachziehen_entfernen() {
        let base = testdir("verknuepfungen");
        let (dir, first) = (base.join("Desktop"), root(&base, "Größe ä"));
        assert_eq!(state_in(&dir, &first), Status::Off);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Writer.lnk"), "fremd").unwrap();
        set_in(&dir, &first, true).unwrap();
        assert_eq!((state_in(&dir, &first), std::fs::read_dir(&dir).unwrap().count()), (Status::On, 7));
        assert_eq!(read_link(&dir.join("Calc (Liboject).lnk")).unwrap(), Program::Calc.exe(&first));
        // Eine zweite Kopie sieht fremde Verknüpfungen und lässt sie in Ruhe
        let second = root(&base, "zweite");
        assert_eq!(state_in(&dir, &second), Status::Off);
        set_in(&dir, &second, false).unwrap();
        assert_eq!(state_in(&dir, &first), Status::On);
        // Verschoben
        let moved = base.join("woanders");
        std::fs::rename(&first, &moved).unwrap();
        assert_eq!(state_in(&dir, &moved), Status::Moved);
        set_in(&dir, &moved, true).unwrap();
        assert_eq!((state_in(&dir, &moved), read_link(&dir.join("Draw (Liboject).lnk")).unwrap()), (Status::On, Program::Draw.exe(&moved)));
        set_in(&dir, &moved, false).unwrap();
        let left: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(left, ["Writer.lnk"]);
    }

    /// Nur was installiert ist, und wer schon die vier von früher hat, behält den Haken.
    #[test]
    fn only_installed_programs() {
        let base = testdir("verknuepfung_fehlt");
        let (dir, root) = (base.join("Desktop"), root(&base, "LibreOffice"));
        std::fs::remove_file(Program::Base.exe(&root)).unwrap();
        set_in(&dir, &root, true).unwrap();
        let there = || Program::ALL.into_iter().filter(|p| link_path(&dir, *p).exists()).count();
        assert_eq!((there(), link_path(&dir, Program::Base).exists(), state_in(&dir, &root)), (5, false, Status::On));
        std::fs::remove_file(link_path(&dir, Program::Math)).unwrap();
        assert_eq!(state_in(&dir, &root), Status::On, "wie bis 1.1.1");
        // Abgewählt: beim nächsten Einrichten geht die Verknüpfung mit
        set_in(&dir, &root, true).unwrap();
        std::fs::remove_file(Program::Math.exe(&root)).unwrap();
        drop_missing_in(&dir, &root);
        assert_eq!((there(), link_path(&dir, Program::Math).exists()), (4, false));
    }

    #[test]
    fn ein_einzelner_eintrag_ist_noch_kein_haken() {
        let base = testdir("verknuepfung_einzeln");
        let (dir, old) = (base.join("Start"), root(&base, "alt"));
        std::fs::create_dir_all(&dir).unwrap();
        // So bleibt es nach dem Anheften von Writer zurück
        write_program(&link_path(&dir, Program::Writer), Program::Writer, &old).unwrap();
        assert_eq!(state_in(&dir, &old), Status::Off);
        let new = base.join("neu");
        std::fs::rename(&old, &new).unwrap();
        assert_eq!(state_in(&dir, &new), Status::Moved);
        repair_in(&dir, &new).unwrap();
        assert_eq!(read_link(&link_path(&dir, Program::Writer)).unwrap(), Program::Writer.exe(&new));
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "nichts Neues dazu");
    }

    #[test]
    fn kennung_steht_in_der_verknuepfung() {
        let base = testdir("verknuepfung_kennung");
        let root = root(&base, "x");
        let file = base.join("w.lnk");
        write_program(&file, Program::Writer, &root).unwrap();
        let bytes: Vec<u16> = std::fs::read(&file).unwrap().windows(2).map(|w| u16::from_le_bytes([w[0], w[1]])).collect();
        let id: Vec<u16> = "TheDocumentFoundation.LibreOffice.Writer".encode_utf16().collect();
        assert!(bytes.iter().step_by(1).enumerate().any(|(i, _)| id.iter().enumerate().all(|(k, c)| bytes.get(i + 2 * k) == Some(c))));
    }
}
