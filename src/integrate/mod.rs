//! Einbindung in Windows, alles nur für den angemeldeten Benutzer und nur auf Wunsch.

pub mod beside;
pub mod filetypes;
pub mod pin;
pub mod shortcuts;

use crate::error::Result;
use shortcuts::Place;
use std::path::Path;

/// Stand einer Einbindung.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Status {
    #[default]
    Off,
    On,
    /// Zeigt auf einen Ordner, den es nicht mehr gibt: Liboject wurde verschoben
    Moved,
}

/// Vergleicht, worauf eine Einbindung zeigt. Eine zweite, noch vorhandene Kopie von Liboject zählt nicht als unsere.
fn status(target: Option<&Path>, ours: &Path) -> Status {
    match target {
        Some(p) if p.to_string_lossy().eq_ignore_ascii_case(&ours.to_string_lossy()) => Status::On,
        Some(p) if !p.exists() => Status::Moved,
        _ => Status::Off,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct State {
    pub desktop: Status,
    pub start_menu: Status,
    /// Neben der exe. Zieht von selbst nach, steht also nie auf `Moved`
    pub beside: Status,
    pub file_types: Status,
}

impl State {
    pub fn moved(&self) -> bool {
        [self.desktop, self.start_menu, self.file_types].contains(&Status::Moved)
    }
}

pub fn state(root: &Path) -> State {
    State { desktop: shortcuts::state(Place::Desktop, root), start_menu: shortcuts::state(Place::StartMenu, root), beside: beside::state(root), file_types: filetypes::state(root) }
}

/// Nach dem Einrichten: Verknüpfungen auf Programme, die jetzt fehlen, etwa das abgewählte Base.
pub fn drop_missing(root: &Path) {
    for place in [Place::Desktop, Place::StartMenu] {
        shortcuts::drop_missing(place, root);
    }
}

/// Zieht nach, was noch auf den alten Ordner zeigt.
pub fn repair(root: &Path) -> Result<()> {
    shortcuts::repair(Place::Desktop, root)?;
    shortcuts::repair(Place::StartMenu, root)?;
    if filetypes::state(root) == Status::Moved {
        filetypes::set(root, true)?;
    }
    Ok(())
}
