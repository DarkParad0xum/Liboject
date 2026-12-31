//! Mit dem echten LibreOffice-Paket: `LIBOJECT_MSI` auf die MSI setzen, dann `cargo test --release --test paket_live -- --ignored`.

use liboject::package::Package;
use std::path::{Path, PathBuf};

fn msi() -> PathBuf {
    std::env::var_os("LIBOJECT_MSI").expect("LIBOJECT_MSI zeigt auf keine MSI").into()
}

fn testdir(name: &str) -> PathBuf {
    let base = std::env::var_os("LIBOJECT_TESTDIR").map_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), r"\target\tests").into(), PathBuf::from);
    let dir = base.join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Prozessortyp aus dem Kopf einer exe oder dll.
fn machine(file: &Path) -> u16 {
    let b = std::fs::read(file).unwrap();
    let at = u32::from_le_bytes(b[0x3c..0x40].try_into().unwrap()) as usize;
    u16::from_le_bytes([b[at + 4], b[at + 5]])
}

#[test]
#[ignore]
fn echtes_paket() {
    let p = Package::open(&msi()).unwrap();
    assert!(p.entries().len() > 19_000, "{}", p.entries().len());
    assert!(p.entries().iter().any(|e| e.path.ends_with("cli-arm64.exe")), "gehört zu Python");
    assert!(p.empty_dirs().iter().any(|d| d == "share/uno_packages/cache"));
    // Umlaut, Leerzeichen und ein langer Pfad
    let dest = testdir("Größe ä").join("x".repeat(90)).join("y".repeat(60));
    let mut last = (0, 0);
    let keep = |f: &str| f.starts_with("program/") || f.starts_with("System64/") || f.starts_with("share/uno_packages/");
    p.unpack(&dest, &keep, &mut |a, b| last = (a, b)).unwrap();
    assert!(last.0 == last.1 && last.1 > 100_000_000, "{last:?}");
    assert_eq!(machine(&dest.join("program/soffice.bin")), 0x8664);
    assert_eq!(machine(&dest.join("System64/vcruntime140.dll")), 0x8664);
    assert!(!dest.join("share/extensions").exists() && !dest.join("share/autotext").exists() && dest.join("share/uno_packages/cache").is_dir());
    assert!(!dest.join("liboject.cab").exists());
    for e in p.entries().iter().filter(|e| keep(&e.path)) {
        assert_eq!(std::fs::metadata(dest.join(&e.path)).map(|m| m.len()).unwrap_or(u64::MAX), e.size, "{}", e.path);
    }
    // Ein Ziel, das sich nicht schreiben lässt, nennt den Grund
    let blocked = testdir("paket_belegt");
    std::fs::create_dir_all(blocked.join("program/soffice.bin")).unwrap();
    let e = p.unpack(&blocked, &|f| f == "program/soffice.bin", &mut |_, _| {}).unwrap_err();
    println!("{e}");
    assert!(e.0.contains("soffice.bin"));
    let _ = std::fs::remove_dir_all(testdir("Größe ä"));
}

/// Namen der fest eingebundenen DLLs aus der Importtabelle.
fn imports(file: &Path) -> Vec<String> {
    let b = std::fs::read(file).unwrap();
    let u32_at = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap()) as usize;
    let u16_at = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]) as usize;
    let pe = u32_at(0x3c);
    if b.get(pe..pe + 4) != Some(b"PE\0\0") {
        return Vec::new();
    }
    let (sections, optional) = (u16_at(pe + 6), pe + 24);
    let table = optional + u16_at(pe + 20);
    let directory = optional + if u16_at(optional) == 0x20b { 112 } else { 96 } + 8;
    let offset = |rva: usize| (0..sections).map(|i| table + i * 40).find_map(|s| (u32_at(s + 12)..u32_at(s + 12) + u32_at(s + 8).max(u32_at(s + 16))).contains(&rva).then(|| rva - u32_at(s + 12) + u32_at(s + 20)));
    let mut out = Vec::new();
    let mut at = match u32_at(directory) {
        0 => return out,
        rva => offset(rva).unwrap(),
    };
    while u32_at(at + 12) != 0 {
        let name = offset(u32_at(at + 12)).unwrap();
        out.push(b[name..].iter().take_while(|c| **c != 0).map(|c| *c as char).collect::<String>().to_lowercase());
        at += 20;
    }
    out
}

/// Was bleibt, darf nichts Abgewähltes fest einbinden, egal welche Gruppen fehlen.
#[test]
#[ignore]
fn keine_dll_fehlt() {
    use liboject::parts::part;
    let p = Package::open(&msi()).unwrap();
    let dest = testdir("importe");
    let binary = |f: &str| f.strip_prefix("program/").is_some_and(|n| !n.contains('/') && [".dll", ".exe", ".bin", ".com", ".pyd"].iter().any(|e| n.ends_with(e)));
    p.unpack(&dest, &binary, &mut |_, _| {}).unwrap();
    let all: Vec<&str> = p.entries().iter().map(|e| e.path.as_str()).filter(|f| binary(f)).collect();
    let mut bad = Vec::new();
    for f in &all {
        for dll in imports(&dest.join(f)) {
            let Some(needed) = all.iter().find(|x| x["program/".len()..].eq_ignore_ascii_case(&dll)) else { continue };
            if part(needed).is_some() && part(needed) != part(f) {
                bad.push(format!("{f} ({:?}) braucht {needed} ({:?})", part(f), part(needed)));
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dest);
    assert!(all.len() > 150, "{}", all.len());
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Reicht das lokale Paket über http weiter, damit der ganze Weg läuft.
fn serve() -> liboject::source::Release {
    use std::io::{Read, Write};
    let file = msi();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/x.msi", listener.local_addr().unwrap());
    let size = std::fs::metadata(&file).unwrap().len();
    let sha256 = std::fs::read_to_string(format!("{}.sha256", file.display())).unwrap()[..64].to_string();
    std::thread::spawn(move || {
        let (mut s, _) = listener.accept().unwrap();
        let _ = s.read(&mut [0u8; 4096]);
        write!(s, "HTTP/1.1 200 OK\r\nContent-Length: {size}\r\nConnection: close\r\n\r\n").unwrap();
        std::io::copy(&mut std::fs::File::open(file).unwrap(), &mut s).unwrap();
    });
    liboject::source::Release { version: "26.8.4".into(), preview: false, file: liboject::download::RemoteFile { url, size, sha256 } }
}

/// Installiert mit dieser Auswahl und wandelt danach mit dem eigenen Profil um.
fn install(name: &str, dropped: liboject::parts::Dropped) -> PathBuf {
    let root = testdir(name).join("Größe ä");
    let mut wish = liboject::config::Wish { dropped, language: Some("de".into()), ..Default::default() };
    wish.defaults = liboject::defaults::Defaults { no_welcome: true, no_tips: true, no_donate: true, no_crash_report: true, no_alien_warning: true, no_splash: true, appearance: liboject::defaults::Appearance::Dark, zoom: Some(120), ..Default::default() };
    let start = std::time::Instant::now();
    let mut last = None;
    liboject::install::install(&root, &serve(), &wish, "de-DE", &mut |s| {
        if last.map(|l| std::mem::discriminant(&l)) != Some(std::mem::discriminant(&s)) {
            println!("{name}: {:.0} s {s:?}", start.elapsed().as_secs_f32());
        }
        last = Some(s);
    })
    .unwrap();
    println!("{name}: {:.0} s fertig", start.elapsed().as_secs_f32());
    assert!(!root.join("Profile").exists(), "der Probestart nimmt ein eigenes Profil");
    std::fs::write(root.join("a.txt"), "Müller 12,50 Formel").unwrap();
    for to in ["docx", "pdf"] {
        let ok = std::process::Command::new(root.join("App/program/soffice.exe")).args(["--headless", "--convert-to", to, "--outdir"]).arg(&root).arg(root.join("a.txt")).status().unwrap();
        assert!(ok.success() && root.join(format!("a.{to}")).is_file(), "{to}");
    }
    assert!(root.join("Profile/user").is_dir(), "das Profil liegt neben App");
    root
}

#[test]
#[ignore]
fn install_vollstaendig() {
    let root = install("live_voll", Default::default());
    assert!(root.join("App/share/fonts/truetype/Carlito-Regular.ttf").is_file() && root.join("App/share/extensions/dict-fr").is_dir());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
#[ignore]
fn install_reduziert() {
    install("live_reduziert", liboject::parts::Dropped::preset(liboject::parts::Preset::Reduced, "de"));
}

#[test]
#[ignore]
fn install_minimal() {
    let root = install("live_minimal", liboject::parts::Dropped::preset(liboject::parts::Preset::Minimal, "de"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
#[ignore]
fn install_alles_abgewaehlt() {
    use liboject::parts::*;
    let all = |l: &[&str]| l.iter().map(|s| s.to_string()).collect();
    let root = install("live_leer", Dropped { parts: Part::ALL.into(), ui: all(LANGUAGES), dicts: all(DICTIONARIES) });
    let _ = std::fs::remove_dir_all(root);
}
