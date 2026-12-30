//! Installieren und Aktualisieren: alles entsteht fertig und geprüft in `.liboject.tmp`, erst dann wechselt der Ordner `App`.

use crate::config::{write_installed, Installed, Wish};
use crate::defaults::{arrange, write_defaults};
use crate::download::{download, Progress, RemoteFile};
use crate::error::{PortableError, Result};
use crate::package::Package;
use crate::source::Release;
use crate::sys::wide;
use crate::version::{compare_versions, Verdict};
use frameject::i18n::{t, tf};
use std::fs;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_SHARING_VIOLATION};
use windows_sys::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, FILE_FLAG_DELETE_ON_CLOSE};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

/// Eigene Namen: neben der exe kann schon anderes liegen
const TEMP: &str = ".liboject.tmp";
const BACKUP: &str = ".liboject.alt";
const LOCK: &str = ".liboject.lock";
/// Für Verwaltungsdaten des Dateisystems und das Wegwerf-Profil
const RESERVE: u64 = 300_000_000;
/// Ein Virenscanner kann den ersten Start sehr lange aufhalten
const TEST_LIMIT: Duration = Duration::from_secs(240);

/// Umgebungsvariablen, die auf ein anderes LibreOffice zeigen können. Damit liefe das falsche.
pub const INHERITED: [&str; 3] = ["URE_BOOTSTRAP", "UNO_PATH", "BRAND_BASE_DIR"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    Checking,
    Downloading(u64, u64),
    Unpacking(u64, u64),
    Arranging,
    Testing,
    Swapping,
}

pub fn app_dir(root: &Path) -> PathBuf {
    root.join("App")
}

fn backup_dir(root: &Path) -> PathBuf {
    root.join(BACKUP)
}

fn fs_err(e: std::io::Error) -> PortableError {
    PortableError(tf("Dateizugriff fehlgeschlagen:\n{}", "File access failed:\n{}", &[&e.to_string()]))
}

fn sharing_violation(e: &std::io::Error) -> bool {
    e.raw_os_error() == Some(ERROR_SHARING_VIOLATION as i32)
}

/// Windows sperrt die Programmdatei eines laufenden Prozesses gegen Schreiben. Das trifft nur dieses LibreOffice, ein
/// daneben installiertes stört nicht.
pub fn in_use(root: &Path) -> bool {
    let bin = app_dir(root).join("program").join("soffice.bin");
    fs::OpenOptions::new().write(true).open(bin).is_err_and(|e| sharing_violation(&e))
}

fn still_open() -> PortableError {
    PortableError(t("LibreOffice ist noch geöffnet.\n\nBitte alle Fenster davon schließen und noch einmal versuchen.", "LibreOffice is still open.\n\nPlease close all its windows and try again.").into())
}

/// `App` gehört nicht zu Liboject: weder LibreOffice noch ein leerer Ordner. Ein Austausch würde es löschen.
fn foreign(root: &Path) -> bool {
    let app = app_dir(root);
    let ours = app.join("program").join("soffice.bin").is_file() || app.join(crate::config::STATE).is_file();
    !ours && fs::read_dir(&app).map_or(app.exists(), |mut all| all.next().is_some())
}

// -- Sperre und Aufräumen

/// Sperrt den Ordner, bis das Ergebnis verfällt. Windows entfernt die Datei dann, auch nach einem Absturz.
fn lock(root: &Path) -> Result<fs::File> {
    let file = fs::OpenOptions::new().write(true).create(true).truncate(true).share_mode(0).custom_flags(FILE_FLAG_DELETE_ON_CLOSE).open(root.join(LOCK));
    file.map_err(|e| {
        if sharing_violation(&e) {
            return PortableError(t("LibreOffice wird gerade in einem anderen Fenster von Liboject eingerichtet.", "LibreOffice is being set up in another Liboject window.").into());
        }
        PortableError(tf("In den Ordner lässt sich nicht schreiben:\n{}\n\n{}", "The folder cannot be written to:\n{}\n\n{}", &[&root.display().to_string(), &e.to_string()]))
    })
}

/// Ein Abbruch mitten im Austausch hinterlässt `.liboject.alt` ohne `App`. Dann kommt die alte Installation zurück.
pub fn restore(root: &Path) -> bool {
    !app_dir(root).exists() && backup_dir(root).is_dir() && lock(root).is_ok_and(|_held| restore_locked(root))
}

fn restore_locked(root: &Path) -> bool {
    !app_dir(root).exists() && fs::rename(backup_dir(root), app_dir(root)).is_ok()
}

/// Räumt weg, was eine abgebrochene Installation liegen ließ. Kann dauern, der alte Stand ist bis zu 1,6 GB groß.
pub fn clean(root: &Path) {
    if !root.join(TEMP).exists() && !backup_dir(root).exists() {
        return;
    }
    if let Ok(_held) = lock(root) {
        let _ = fs::remove_dir_all(root.join(TEMP));
        if app_dir(root).exists() {
            let _ = fs::remove_dir_all(backup_dir(root));
        }
    }
}

// -- Vorher prüfen

fn free_space(dir: &Path) -> Option<u64> {
    let mut free = 0u64;
    let path = wide(&dir.to_string_lossy());
    // SAFETY: Pfad endet mit null, die nicht gewünschten Ausgaben sind null.
    let ok = unsafe { GetDiskFreeSpaceExW(path.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) };
    (ok != 0).then_some(free)
}

fn enough_space(root: &Path, need: u64) -> Result<()> {
    match free_space(root) {
        Some(free) if free < need => {
            let gb = |n: u64| format!("{:.1} GB", n as f64 / 1e9);
            Err(PortableError(tf("Auf dem Laufwerk ist zu wenig Platz.\n\nGebraucht werden {}, frei sind {}.", "There is not enough space on the drive.\n\n{} are needed, {} are free.", &[&gb(need), &gb(free)])))
        }
        _ => Ok(()),
    }
}

pub fn is_step_back(installed: &str, offered: &str) -> bool {
    compare_versions(installed, offered) == Verdict::Newer
}

// -- Probestart

/// `file:///D:/Gr%C3%B6%C3%9Fe`, wie LibreOffice Pfade in `-env:` erwartet.
fn file_url(path: &Path) -> String {
    let path = path.to_string_lossy().replace('\\', "/");
    let mut out = String::from(if path.starts_with("//") { "file:" } else { "file:///" });
    for b in path.bytes() {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'/' | b':' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out += &format!("%{b:02X}"),
        }
    }
    out
}

/// Startet einen Prozess und wartet höchstens `limit`. Danach endet er samt allem, was er selbst gestartet hat.
fn run_limited(cmd: &mut Command, limit: Duration) -> std::io::Result<bool> {
    struct Job(windows_sys::Win32::Foundation::HANDLE);
    impl Drop for Job {
        fn drop(&mut self) {
            // SAFETY: eigenes Handle, das Schließen beendet die Prozesse darin.
            unsafe { CloseHandle(self.0) };
        }
    }
    // SAFETY: ohne Namen und mit Vorgaben, die Struktur darf aus Nullen bestehen.
    let job = unsafe {
        let job = Job(CreateJobObjectW(std::ptr::null(), std::ptr::null()));
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        SetInformationJobObject(job.0, JobObjectExtendedLimitInformation, (&raw const limits).cast(), std::mem::size_of_val(&limits) as u32);
        job
    };
    let mut child = cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW).spawn()?;
    // SAFETY: beide Handles sind gültig.
    unsafe { AssignProcessToJobObject(job.0, child.as_raw_handle()) };
    let start = Instant::now();
    while start.elapsed() < limit {
        if child.try_wait()?.is_some() {
            return Ok(true);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    child.kill()?;
    child.wait()?;
    Ok(false)
}

/// Startet das neue LibreOffice einmal unsichtbar mit Wegwerf-Profil und lässt es eine Datei umwandeln.
fn self_test_within(app: &Path, work: &Path, limit: Duration) -> Result<()> {
    let fail = |why: String| PortableError(tf("Das neu eingerichtete LibreOffice startet nicht. Die bisherige Installation bleibt unverändert.\n\n{}", "The newly set up LibreOffice does not start. The previous installation remains unchanged.\n\n{}", &[&why]));
    fs::create_dir_all(work).map_err(fs_err)?;
    let (text, result) = (work.join("probe.txt"), work.join("probe.odt"));
    fs::write(&text, "Liboject").map_err(fs_err)?;
    let mut cmd = Command::new(app.join("program").join("soffice.exe"));
    cmd.args(["--headless", "--norestore", "--nologo"]).arg(format!("-env:UserInstallation={}", file_url(&work.join("profil")))).args(["--convert-to", "odt", "--outdir"]).arg(work).arg(&text);
    for name in INHERITED {
        cmd.env_remove(name);
    }
    match run_limited(&mut cmd, limit) {
        Err(e) => Err(fail(e.to_string())),
        Ok(false) => Err(fail(tf("Nach {} Sekunden kam keine Antwort.", "There was no response after {} seconds.", &[&limit.as_secs().to_string()]))),
        Ok(true) if fs::metadata(&result).is_ok_and(|m| m.len() > 0) => Ok(()),
        Ok(true) => Err(fail(t("Die Probedatei wurde nicht umgewandelt.", "The test file was not converted.").into())),
    }
}

pub fn self_test(app: &Path, work: &Path) -> Result<()> {
    self_test_within(app, work, TEST_LIMIT)
}

// -- Austausch

/// So lange hält ein Virenscanner eine frische Datei fest
const PATIENCE: Duration = if cfg!(test) { Duration::from_millis(500) } else { Duration::from_secs(15) };

/// Benennt einen Ordner um. Solange darin noch eine Datei offen ist, verweigert Windows das.
fn rename_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    const ACCESS_DENIED: i32 = 5;
    let start = Instant::now();
    loop {
        match fs::rename(from, to) {
            Err(e) if (sharing_violation(&e) || e.raw_os_error() == Some(ACCESS_DENIED)) && start.elapsed() < PATIENCE => std::thread::sleep(Duration::from_millis(100)),
            result => return result,
        }
    }
}

/// `App` wird `.liboject.alt`, `new` wird `App`. Scheitert der zweite Schritt, geht der erste zurück.
fn swap(root: &Path, new: &Path) -> Result<()> {
    let (app, backup) = (app_dir(root), backup_dir(root));
    let had_old = app.exists();
    if had_old {
        fs::remove_dir_all(&backup).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) }).map_err(fs_err)?;
        rename_dir(&app, &backup).map_err(fs_err)?;
    }
    if let Err(e) = rename_dir(new, &app) {
        if had_old {
            let _ = rename_dir(&backup, &app);
        }
        return Err(fs_err(e));
    }
    // Bleibt etwas liegen, räumt `clean` es beim nächsten Start weg
    let _ = fs::remove_dir_all(&backup);
    Ok(())
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for e in fs::read_dir(from)? {
        let e = e?;
        let target = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_dir(&e.path(), &target)?;
        } else {
            fs::copy(e.path(), &target)?;
        }
    }
    Ok(())
}

/// Ein älteres LibreOffice liest das neuere Profil womöglich nicht ganz, deshalb bleibt eine Kopie unter der alten Version.
fn keep_profile(root: &Path, version: &str) -> Result<()> {
    let profile = root.join("Profile");
    if !profile.is_dir() {
        return Ok(());
    }
    let name = |n: u32| root.join(if n == 1 { format!("Profile {version}") } else { format!("Profile {version} ({n})") });
    let copy = (1..).map(name).find(|p| !p.exists()).unwrap_or_else(|| name(1));
    copy_dir(&profile, &copy).map_err(|e| {
        let _ = fs::remove_dir_all(&copy);
        fs_err(e)
    })
}

struct Tools<'a> {
    download: &'a dyn Fn(&RemoteFile, &Path, Progress) -> Result<()>,
    unpack: &'a dyn Fn(&Path, &Path, &dyn Fn(&str) -> bool, Progress) -> Result<()>,
    self_test: &'a dyn Fn(&Path, &Path) -> Result<()>,
}

/// Lädt `release` und richtet es nach `wish` ein. `windows` ist die Sprache von Windows. Schlägt etwas fehl, bleibt die
/// vorhandene Installation, wie sie war.
pub fn install(root: &Path, release: &Release, wish: &Wish, windows: &str, on_step: &mut dyn FnMut(Step)) -> Result<()> {
    let tools = Tools { download: &|file, dest, p| download(file, dest, p), unpack: &|msi, dest, keep, p| Package::open(msi)?.unpack(dest, keep, p), self_test: &self_test };
    install_with(root, release, wish, windows, on_step, &tools)
}

fn install_with(root: &Path, release: &Release, wish: &Wish, windows: &str, on_step: &mut dyn FnMut(Step), tools: &Tools) -> Result<()> {
    on_step(Step::Checking);
    if in_use(root) {
        return Err(still_open());
    }
    if foreign(root) {
        let app = app_dir(root).display().to_string();
        return Err(PortableError(tf(
            "In diesem Ordner liegt schon etwas anderes als LibreOffice:\n{}\n\nLiboject braucht ihn für sich. Bitte Liboject.exe in einen eigenen Ordner legen.",
            "This folder already contains something other than LibreOffice:\n{}\n\nLiboject needs it for itself. Please put Liboject.exe into a folder of its own.",
            &[&app],
        )));
    }
    fs::create_dir_all(root).map_err(fs_err)?;
    let _held = lock(root)?;
    restore_locked(root);
    let temp = root.join(TEMP);
    let _ = fs::remove_dir_all(&temp);
    let result = install_locked(root, &temp, release, wish, windows, on_step, tools);
    let _ = fs::remove_dir_all(&temp);
    result
}

fn install_locked(root: &Path, temp: &Path, release: &Release, wish: &Wish, windows: &str, on_step: &mut dyn FnMut(Step), tools: &Tools) -> Result<()> {
    let language = wish.target_language(windows);
    // Paket, das Cabinet daraus und das Ausgepackte liegen kurz nebeneinander
    enough_space(root, release.file.size * 2 + wish.dropped.estimate(&language) + RESERVE)?;
    fs::create_dir_all(temp).map_err(fs_err)?;
    let (msi, app) = (temp.join("LibreOffice.msi"), temp.join("App"));
    (tools.download)(&release.file, &msi, &mut |a, b| on_step(Step::Downloading(a, b)))?;
    (tools.unpack)(&msi, &app, &|f| wish.dropped.keeps(f, &language), &mut |a, b| on_step(Step::Unpacking(a, b)))?;
    let _ = fs::remove_file(&msi);
    on_step(Step::Arranging);
    arrange(&app, &wish.defaults, wish.language.as_deref())?;
    write_installed(&app, &Installed { version: release.version.clone(), dropped: wish.dropped.clone(), language })?;
    on_step(Step::Testing);
    (tools.self_test)(&app, &temp.join("probe"))?;
    on_step(Step::Swapping);
    if in_use(root) {
        return Err(still_open());
    }
    if let Some(old) = crate::config::installed(&app_dir(root)).filter(|i| is_step_back(&i.version, &release.version)) {
        keep_profile(root, &old.version)?;
    }
    swap(root, &app)
}

/// Ändert nur Sprache und Voreinstellungen, die Dateien passen schon. Startet LibreOffice damit nicht, gelten die alten.
pub fn change_defaults(root: &Path, wish: &Wish) -> Result<()> {
    change_defaults_with(root, wish, &self_test)
}

fn change_defaults_with(root: &Path, wish: &Wish, test: &dyn Fn(&Path, &Path) -> Result<()>) -> Result<()> {
    if in_use(root) {
        return Err(still_open());
    }
    let _held = lock(root)?;
    let (app, temp) = (app_dir(root), root.join(TEMP));
    let files = [app.join("program").join("soffice.ini"), app.join("share").join("registry").join("liboject.xcd")];
    let before = files.each_ref().map(|f| fs::read(f).ok());
    let result = write_defaults(&app, &wish.defaults, wish.language.as_deref()).and_then(|()| test(&app, &temp.join("probe")));
    if result.is_err() {
        for (file, old) in files.iter().zip(before) {
            let _ = match old {
                Some(text) => fs::write(file, text),
                None => fs::remove_file(file),
            };
        }
    }
    let _ = fs::remove_dir_all(&temp);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::installed;
    use crate::parts::{Dropped, Preset};
    use crate::testutil::testdir;
    use std::cell::RefCell;

    fn put(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn read(path: &Path) -> String {
        fs::read_to_string(path).unwrap()
    }

    /// Ordner mit installiertem LibreOffice `version`.
    fn root(name: &str, version: &str) -> PathBuf {
        let root = testdir(name).join("Liboject ä");
        put(&app_dir(&root).join("program/soffice.bin"), "alt");
        write_installed(&app_dir(&root), &Installed { version: version.into(), dropped: Dropped::default(), language: "de".into() }).unwrap();
        put(&root.join("Profile/user/registrymodifications.xcu"), "meins");
        root
    }

    fn release(version: &str) -> Release {
        Release { version: version.into(), preview: false, file: RemoteFile { url: String::new(), size: 1000, sha256: "x".into() } }
    }

    fn fake_unpack(dest: &Path) -> Result<()> {
        put(&dest.join("program/soffice.bin"), "neu");
        put(&dest.join("program/bootstrap.ini"), "[Bootstrap]\r\nUserInstallation=x\r\n");
        put(&dest.join("program/soffice.ini"), "[Bootstrap]\nLogo=1\n");
        fs::create_dir_all(dest.join("share/registry"))?;
        Ok(())
    }

    /// Läuft mit Attrappen, zurück kommen Ergebnis und Schritte.
    fn run(root: &Path, version: &str, test: &dyn Fn(&Path) -> Result<()>) -> (Result<()>, Vec<Step>) {
        let steps = RefCell::new(Vec::new());
        let tools = Tools {
            download: &|_, dest, progress| {
                progress(1000, 1000);
                Ok(fs::write(dest, "msi")?)
            },
            unpack: &|msi, dest, _, progress| {
                assert_eq!(read(msi), "msi");
                progress(5, 5);
                fake_unpack(dest)
            },
            self_test: &|app, _| test(app),
        };
        let result = install_with(root, &release(version), &Wish::default(), "de", &mut |s| steps.borrow_mut().push(s), &tools);
        (result, steps.into_inner())
    }

    #[test]
    fn neu_und_aktualisieren() {
        let root = testdir("inst_neu").join("noch nicht da");
        let seen = |app: &Path| {
            // Beim Probestart ist alles schon eingerichtet
            assert!(read(&app.join("program/bootstrap.ini")).contains("$ORIGIN/../../Profile") && app.join("share/registry/liboject.xcd").is_file());
            Ok(())
        };
        let (r, steps) = run(&root, "26.8.3", &seen);
        r.unwrap();
        assert_eq!(steps, [Step::Checking, Step::Downloading(1000, 1000), Step::Unpacking(5, 5), Step::Arranging, Step::Testing, Step::Swapping]);
        assert_eq!(installed(&app_dir(&root)).unwrap().version, "26.8.3");
        put(&root.join("Profile/user/registrymodifications.xcu"), "meins");
        run(&root, "26.8.4", &seen).0.unwrap();
        assert_eq!(installed(&app_dir(&root)).unwrap().version, "26.8.4");
        assert_eq!(read(&root.join("Profile/user/registrymodifications.xcu")), "meins");
        let mut left: Vec<String> = fs::read_dir(&root).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into()).collect();
        left.sort();
        assert_eq!(left, ["App", "Profile"], "keine Reste und keine Profilkopie");
    }

    #[test]
    fn fremde_ordner_bleiben_unberuehrt() {
        // Nur die exe in einen Ordner kopiert, in dem schon anderes liegt
        let root = testdir("inst_fremd").join("Portable");
        for f in ["App/anderes.exe", ".tmp/entwurf.txt", "App.alt/wichtig.txt"] {
            put(&root.join(f), "fremd");
        }
        let all_there = || ["App/anderes.exe", ".tmp/entwurf.txt", "App.alt/wichtig.txt"].iter().all(|f| read(&root.join(f)) == "fremd");
        restore(&root);
        clean(&root);
        assert!(all_there());
        let (r, steps) = run(&root, "26.8.4", &|_| Ok(()));
        assert!(r.unwrap_err().0.contains("App"), "sagt, woran es liegt");
        assert_eq!(steps, [Step::Checking], "vor dem Download");
        assert!(all_there());
        // Ein leerer Ordner stört nicht
        fs::remove_dir_all(root.join("App")).unwrap();
        fs::create_dir(root.join("App")).unwrap();
        run(&root, "26.8.4", &|_| Ok(())).0.unwrap();
        assert_eq!(read(&root.join(".tmp/entwurf.txt")), "fremd");
        assert_eq!(read(&root.join("App.alt/wichtig.txt")), "fremd");
    }

    #[test]
    fn rueckschritt_kopiert_das_profil() {
        let root = root("inst_zurueck", "26.8.4");
        run(&root, "26.2.7", &|_| Ok(())).0.unwrap();
        assert_eq!(read(&root.join("Profile 26.8.4/user/registrymodifications.xcu")), "meins");
        assert_eq!(read(&root.join("Profile/user/registrymodifications.xcu")), "meins");
        // Beim zweiten Mal bleibt die erste Kopie
        run(&root, "26.8.4", &|_| Ok(())).0.unwrap();
        put(&root.join("Profile/user/registrymodifications.xcu"), "später");
        run(&root, "26.2.7", &|_| Ok(())).0.unwrap();
        assert_eq!(read(&root.join("Profile 26.8.4/user/registrymodifications.xcu")), "meins");
        assert_eq!(read(&root.join("Profile 26.8.4 (2)/user/registrymodifications.xcu")), "später");
        assert!(is_step_back("26.8.4", "26.2.7") && !is_step_back("26.8.3", "26.8.4") && !is_step_back("26.8.4", "26.8.4") && !is_step_back("", "26.2.7"));
    }

    #[test]
    fn scheitert_der_probestart_bleibt_alles_beim_alten() {
        let root = root("inst_probe", "26.8.3");
        let (r, steps) = run(&root, "26.2.7", &|_| Err(PortableError("startet nicht".into())));
        assert_eq!((r.unwrap_err().0.as_str(), steps.last()), ("startet nicht", Some(&Step::Testing)));
        assert_eq!(read(&app_dir(&root).join("program/soffice.bin")), "alt");
        assert!(!root.join(TEMP).exists() && !root.join("Profile 26.8.3").exists() && !backup_dir(&root).exists());
    }

    #[test]
    fn offenes_libreoffice_bricht_vor_dem_download_ab() {
        let root = root("inst_offen", "26.8.3");
        let bin = app_dir(&root).join("program/soffice.bin");
        fs::copy(r"C:\Windows\System32\PING.EXE", &bin).unwrap();
        assert!(!in_use(&root));
        let mut child = Command::new(&bin).args(["-n", "30", "127.0.0.1"]).stdout(Stdio::null()).creation_flags(CREATE_NO_WINDOW).spawn().unwrap();
        let used = in_use(&root);
        let (r, steps) = run(&root, "26.8.4", &|_| Ok(()));
        let alive = child.try_wait().unwrap().is_none();
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(used && alive, "erkannt und nicht beendet");
        assert!(r.unwrap_err().0.contains("LibreOffice ist noch geöffnet") && steps == [Step::Checking]);
        // Jemand startet es, während geladen wird
        let started = RefCell::new(None);
        let (r, _) = run(&root, "26.8.4", &|_| {
            *started.borrow_mut() = Some(Command::new(&bin).args(["-n", "30", "127.0.0.1"]).stdout(Stdio::null()).creation_flags(CREATE_NO_WINDOW).spawn().unwrap());
            Ok(())
        });
        let mut child = started.into_inner().unwrap();
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(r.unwrap_err().0.contains("LibreOffice ist noch geöffnet"));
        assert_eq!(installed(&app_dir(&root)).unwrap().version, "26.8.3");
    }

    #[test]
    fn abbruch_mitten_im_austausch() {
        let root = root("inst_abbruch", "26.8.3");
        fs::rename(app_dir(&root), backup_dir(&root)).unwrap();
        put(&root.join(TEMP).join("App/x"), "halb");
        let held = lock(&root).unwrap();
        assert!(!restore(&root), "ein anderes Fenster installiert gerade");
        assert!(lock(&root).unwrap_err().0.contains("anderen Fenster"));
        drop(held);
        assert!(restore(&root));
        assert_eq!(installed(&app_dir(&root)).unwrap().version, "26.8.3");
        // Danach verschwinden die Reste, auch ein Altstand neben dem fertigen neuen
        put(&backup_dir(&root).join("x"), "alt");
        clean(&root);
        assert!(app_dir(&root).is_dir() && !backup_dir(&root).exists() && !root.join(TEMP).exists() && !root.join(LOCK).exists());
        assert!(!restore(&root));
    }

    #[test]
    fn klemmt_der_austausch_bleibt_die_alte() {
        let root = root("inst_klemmt", "26.8.3");
        // Ohne Freigabe geöffnet, damit lässt sich App nicht umbenennen
        put(&app_dir(&root).join("license.txt"), "x");
        let held = fs::OpenOptions::new().read(true).share_mode(0).open(app_dir(&root).join("license.txt")).unwrap();
        let r = run(&root, "26.8.4", &|_| Ok(())).0;
        drop(held);
        assert!(r.is_err());
        assert_eq!(installed(&app_dir(&root)).unwrap().version, "26.8.3");
        assert!(!backup_dir(&root).exists() && !root.join(TEMP).exists());
    }

    #[test]
    fn zu_wenig_platz() {
        let root = testdir("inst_platz");
        let e = enough_space(&root, u64::MAX / 2).unwrap_err().0;
        assert!(e.contains("GB") && e.contains("frei"), "{e}");
        enough_space(&root, 1000).unwrap();
    }

    #[test]
    fn schreibgeschuetzt() {
        let root = testdir("inst_schutz").join("Programme");
        fs::create_dir_all(&root).unwrap();
        let user = std::env::var("USERNAME").unwrap();
        let acl = |a: &[&str]| assert!(Command::new("icacls").arg(&root).args(a).stdout(Stdio::null()).creation_flags(CREATE_NO_WINDOW).status().unwrap().success());
        acl(&["/deny", &format!("{user}:(W)")]);
        let (r, steps) = run(&root, "26.8.4", &|_| Ok(()));
        acl(&["/remove:d", &user]);
        let e = r.unwrap_err().0;
        assert!(e.contains("Programme") && e.contains("nicht schreiben"), "{e}");
        assert_eq!(steps, [Step::Checking]);
    }

    #[test]
    fn auswahl_kommt_an() {
        let root = testdir("inst_auswahl");
        let wish = Wish { dropped: Dropped::preset(Preset::Reduced, "de"), ..Default::default() };
        let seen = RefCell::new((false, false));
        let tools = Tools {
            download: &|_, dest, _| Ok(fs::write(dest, "msi")?),
            unpack: &|_, dest, keep, _| {
                *seen.borrow_mut() = (keep("program/resource/de/x"), keep("program/resource/fr/x"));
                fake_unpack(dest)
            },
            self_test: &|_, _| Ok(()),
        };
        install_with(&root, &release("26.8.4"), &wish, "de", &mut |_| {}, &tools).unwrap();
        assert_eq!(seen.into_inner(), (true, false));
        assert_eq!(installed(&app_dir(&root)).unwrap().dropped, wish.dropped);
    }

    #[test]
    fn dateiadresse() {
        assert_eq!(file_url(Path::new(r"D:\Größe ä\100%\x")), "file:///D:/Gr%C3%B6%C3%9Fe%20%C3%A4/100%25/x");
        assert_eq!(file_url(Path::new(r"\\server\Freigabe\x")), "file://server/Freigabe/x");
    }

    #[test]
    fn haengt_der_probestart_endet_er() {
        let start = Instant::now();
        let ping = |n: &str, limit| run_limited(Command::new("ping").args(["-n", n, "127.0.0.1"]), Duration::from_millis(limit)).unwrap();
        assert!(!ping("30", 300) && start.elapsed() < Duration::from_secs(5));
        assert!(ping("1", 20_000));
    }

    #[test]
    fn voreinstellungen_nachtraeglich() {
        let root = testdir("inst_vorgaben");
        fake_unpack(&app_dir(&root)).unwrap();
        let ini = app_dir(&root).join("program/soffice.ini");
        let xcd = app_dir(&root).join("share/registry/liboject.xcd");
        let mut wish = Wish::default();
        wish.defaults.no_splash = true;
        // Der erste Versuch startet nicht: alles wie vorher, auch die fehlende Datei
        assert!(change_defaults_with(&root, &wish, &|_, _| Err(PortableError("nein".into()))).is_err());
        assert!(read(&ini).contains("Logo=1") && !xcd.exists());
        change_defaults_with(&root, &wish, &|_, _| Ok(())).unwrap();
        assert!(read(&ini).contains("Logo=0") && read(&xcd).contains("AutoCheckEnabled") && !root.join(TEMP).exists());
    }

    #[test]
    fn probestart_erkennt_fehler() {
        let app = testdir("inst_probestart");
        // Beendet sich sofort, ohne etwas umzuwandeln
        fs::create_dir_all(app.join("program")).unwrap();
        fs::copy(r"C:\Windows\System32\where.exe", app.join("program/soffice.exe")).unwrap();
        assert!(self_test_within(&app, &app.join("probe"), TEST_LIMIT).unwrap_err().0.contains("startet nicht"));
        assert!(self_test_within(&testdir("inst_probe_leer"), &app.join("probe"), TEST_LIMIT).is_err());
    }
}
