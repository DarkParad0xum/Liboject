//! Oberfläche aus Frameject (`vendor/frameject`).
//!
//! Bildschirmfoto mit Beispieldaten, ohne Netz: `--screenshot <png> [--dialog <name>] [--stand <name>] [--umfang reduziert|minimal]
//! [--windows en-US] [--pin writer]
//! [--set "modus=Dark;theme=nord;schrift=Segoe UI;verlauf=nein;sprache=en-US"]`. Namen: `App::open` und `Model::demo`.

mod app;
mod integrate;
mod model;
mod parts;
mod settings;
mod source;
mod tiles;

use crate::language;
use crate::parts::{Dropped, Preset};
use crate::sys::{message_box, MbKind};
use frameject::i18n::{t, tf};
use frameject::shot::Shot;
use frameject::window::{self, WindowOptions};
use settings::Settings;
use std::path::PathBuf;

fn arg(name: &str) -> String {
    std::env::args().skip_while(|a| a != name).nth(1).unwrap_or_default()
}

fn icon() -> egui::IconData {
    let img = image::load_from_memory(include_bytes!("../../assets/liboject.png")).map(|i| i.into_rgba8()).unwrap_or_default();
    egui::IconData { width: img.width(), height: img.height(), rgba: img.into_raw() }
}

/// Absturzberichte liegen je Person auf dem PC, der Programmordner kann schreibgeschützt sein.
fn crash_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map_or_else(std::env::temp_dir, Into::into).join("Liboject").join("abstuerze")
}

const SIZE: [f32; 2] = [820.0, 500.0];

/// Ordner der exe, dort liegen auch LibreOffice und das Profil.
fn app_root() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(Into::into)).unwrap_or_else(|| PathBuf::from("."))
}

/// Öffnet das Fenster und kehrt erst nach dem Schließen zurück. Rückgabe ist der Exit-Code.
pub fn run() -> i32 {
    let shot = Shot::from_args();
    let crashes = crash_dir();
    frameject::crash::install(concat!("Liboject ", env!("CARGO_PKG_VERSION")), &crashes);
    let root = if shot.is_some() { PathBuf::from(r"D:\Liboject") } else { app_root() };
    let file = root.join("Liboject.json");
    let mut settings = if shot.is_some() { Settings::default() } else { Settings::load(&file) };
    for (name, value) in arg("--set").split(';').filter_map(|p| p.split_once('=')) {
        settings.set(name, value);
    }
    // Fotos sollen auf jedem Rechner gleich aussehen
    let windows = match arg("--windows") {
        _ if shot.is_none() => language::windows(),
        w if w.is_empty() => "de-DE".into(),
        w => w,
    };
    frameject::i18n::set_lang(language::ui_language(settings.language, &windows));
    if std::env::args().any(|a| a == "--pin") {
        return integrate::run_pin(&arg("--pin"), &root, settings, shot);
    }
    let options = WindowOptions {
        title: app::NAME.into(),
        size: SIZE,
        min_size: SIZE,
        place: settings.place,
        text_size: settings.size,
        icon: Some(icon()),
        screenshot_mode: shot.is_some(),
        dark: Some(settings.look.palette().dark),
        closing_text: t("Es läuft noch eine Installation.", "An installation is still running.").into(),
        ..Default::default()
    };
    let result = window::run(options, move |ctx, hwnd| {
        frameject::fonts::install(ctx, &settings.font);
        settings.look.apply(ctx);
        let demo = shot.is_some();
        let wake = ctx.clone();
        let mut model = model::Model::new(&root, windows, move || wake.request_repaint());
        if demo {
            let own = if arg("--windows").starts_with("en") { "en-US" } else { "de" };
            match arg("--umfang").as_str() {
                "reduziert" => model.wish.dropped = Dropped::preset(Preset::Reduced, own),
                "minimal" => model.wish.dropped = Dropped::preset(Preset::Minimal, own),
                _ => {}
            }
            model.demo(&arg("--stand"));
        } else {
            crate::selfupdate::tidy(&root);
            model.begin();
            if settings.updates {
                model.check_own(false);
            }
        }
        let mut app = app::App::new(hwnd, icon(), model, settings, file, root, shot);
        if demo {
            app.open(ctx, &arg("--dialog"));
        } else if let Some(c) = frameject::crash::take(&crashes).pop() {
            app.say(tf("Beim letzten Mal ist ein Fehler aufgetreten. Bericht: {}", "An error occurred last time. Report: {}", &[&c.path.display().to_string()]));
        }
        if !demo {
            app.look_after_move();
        }
        Box::new(app)
    });
    match result {
        Ok(()) => 0,
        Err(e) => {
            message_box(app::NAME, &e, MbKind::Error);
            1
        }
    }
}

#[cfg(test)]
mod tests {
    /// Änderungen am Gerüst gehören ins Repo Frameject.
    #[test]
    fn frameject_is_untouched() {
        frameject::copy::check(concat!(env!("CARGO_MANIFEST_DIR"), "/vendor/frameject")).unwrap();
    }

    /// Neue Pakete brauchen ihren Lizenztext: `python werkzeuge/lizenzen.py`.
    #[test]
    fn licenses_match_the_packages() {
        use sha2::{Digest, Sha256};
        let lock = include_str!("../../Cargo.lock").replace("\r\n", "\n");
        let value = |line: &str| line.split('"').nth(1).unwrap_or_default().to_string();
        let mut list = String::new();
        for block in lock.split("[[package]]").skip(1) {
            let mut lines = block.trim_start().lines();
            let (name, version) = (value(lines.next().unwrap()), value(lines.next().unwrap()));
            if name != "liboject" && name != "frameject" {
                list += &format!("{name} {version}\n");
            }
        }
        let stamp: String = Sha256::digest(list).iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(include_str!("../../werkzeuge/lizenzen.stand").trim(), stamp, "werkzeuge/lizenzen.py aufrufen");
    }
}
