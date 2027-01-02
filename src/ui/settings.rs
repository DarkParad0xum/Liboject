//! Aussehen und Fensterplatz in `Liboject.json` neben der exe, damit alles portabel bleibt.

use crate::json_out::{read_object as read, update_object};
use frameject::i18n::{lang_setting, Lang};
use frameject::placement::Place;
use frameject::theme::{Choice, ThemeMode};
use serde_json::{Map, Value};
use std::path::Path;

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub look: Choice,
    pub font: String,
    /// Schriftgröße in Prozent
    pub size: u32,
    pub place: Option<Place>,
    /// Im Menü gewählte Sprache, ohne Auswahl entscheidet Windows
    pub language: Option<Lang>,
    /// Beim Start nach einer neuen Ausgabe von Liboject suchen
    pub updates: bool,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings { look: Choice::default(), font: frameject::fonts::UI_FONTS[0].into(), size: frameject::view::STANDARD_SIZE, place: None, language: None, updates: true }
    }
}

impl Settings {
    pub fn load(path: &Path) -> Settings {
        let mut s = Settings::default();
        let all = read(path);
        for (name, value) in all.get("ansicht").and_then(Value::as_object).into_iter().flatten() {
            match value {
                Value::Bool(b) => s.set(name, if *b { "ja" } else { "nein" }),
                Value::String(v) => s.set(name, v),
                _ => {}
            }
        }
        s.place = all.get("fenster").and_then(Value::as_str).and_then(Place::parse);
        s
    }

    /// Eine Einstellung nach Namen, auch für `--set`.
    pub fn set(&mut self, name: &str, value: &str) {
        match name {
            "modus" => self.look.mode = ThemeMode::from_setting(value),
            "theme" => self.look.set_look(value),
            "verlauf" => self.look.gloss = value == "ja",
            "sprache" => self.language = crate::language::from_setting(value),
            "updates" => self.updates = value != "nein",
            "schrift" => self.font = value.into(),
            "schriftgroesse" => self.size = frameject::view::known_size(value.parse().unwrap_or_default()),
            _ => {}
        }
    }

    /// `Null`: nichts zu speichern
    fn view(&self) -> [(&'static str, Value); 7] {
        [
            ("modus", Value::from(self.look.mode.setting())),
            ("theme", Value::from(self.look.look_setting())),
            ("verlauf", Value::from(self.look.gloss)),
            ("schrift", Value::from(self.font.as_str())),
            ("schriftgroesse", Value::from(self.size.to_string())),
            ("updates", Value::from(self.updates)),
            ("sprache", self.language.map_or(Value::Null, |l| lang_setting(l).into())),
        ]
    }

    /// Alles andere in der Datei bleibt stehen, dort steht auch die Auswahl der Bestandteile.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        update_object(path, |all| {
            let view = all.entry("ansicht").or_insert(Value::Null);
            if !view.is_object() {
                *view = Value::Object(Map::new());
            }
            for (name, value) in self.view().into_iter().filter(|(_, v)| !v.is_null()) {
                view[name] = value;
            }
            if let Some(p) = self.place {
                all.insert("fenster".into(), p.to_string().into());
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::testdir;

    #[test]
    fn hin_und_zurueck() {
        let path = testdir("settings").join("Liboject.json");
        assert_eq!(Settings::load(&path), Settings::default(), "ohne Datei");
        std::fs::write(&path, r#"{"auswahl": {"x": 1}, "ansicht": 5}"#).unwrap();
        let mut s = Settings { place: Place::parse("10:20:600:400:96"), font: "Segoe UI".into(), size: 125, updates: false, ..Default::default() };
        s.look = Choice::new(ThemeMode::Dark, "papier fjord", false);
        s.save(&path).unwrap();
        assert_eq!(Settings::load(&path), s);
        assert_eq!(read(&path)["auswahl"]["x"], 1);
        assert!(!std::fs::read_to_string(&path).unwrap().contains("sprache"), "erst nach einer Auswahl");
        let s = Settings { language: Some(Lang::En), ..s };
        s.save(&path).unwrap();
        assert_eq!(Settings::load(&path), s);
        std::fs::write(&path, "kaputt").unwrap();
        assert_eq!(Settings::load(&path), Settings::default());
    }
}
