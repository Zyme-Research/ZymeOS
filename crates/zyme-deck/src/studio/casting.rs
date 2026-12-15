//! Foundry at the table ([367]): what `FoundryEditor.jsx` does that its
//! reducer can't, here the studio's, as a session's table is. The Foundry
//! door on the opening page checks and keeps the folders as Begin session
//! does, then the canvas becomes the face, white at 2235 × 3120, under
//! the same camera. Choosing or dealing a commission puts every plate on
//! the table (read on the worker for their tiles); taking one reads it
//! onto the face as the topmost layer, its tint its filter, and deals the
//! panel's twelve as a card's grid. The picture taken is read on the
//! worker, fitted whole inside the face, and goes under the plate, in hand
//! as a card is (`foundry::panel::Art`), so a press picks it, the mask
//! brush paints it, the arranging keys move it and undo is the canvas's,
//! exactly as a placement's.
//!
//! Nothing here deals from the deck: a session and a cast never cross,
//! and "← setup" lets a cast go as it lets a piece go.

use std::path::PathBuf;

use image::RgbaImage;
use zyme_format::{Document, Layer};
use zyme_io::Drawn;

use super::{GROUND, Grid, Panel, Said, Studio, Work};
use crate::card::{self, Control, Ctx, Input};
use crate::foundry::commission::{self, Commission};
use crate::foundry::panel::{self, Art};
use crate::foundry::plates::{self, AS_PRINTED};
use crate::foundry::{self, Action, Foundry, PANEL_GRID, Phase};
use crate::guide::Area;
use crate::opening::{self, Mode};

/// The layer the plate lies in, over everything.
const PLATE: &str = "plate";

/// `uiText.json`'s `foundry` words the panel and the pages say.
pub const COMMISSION_TITLE: &str = "THE COMMISSION";
pub const COMMISSION_PANEL: &str = "A cast is one session for one face. Pick the card from the grid. Its name and type line will follow it onto the plate.";
pub const PLATE_TITLE: &str = "THE PLATE";
pub const RUN_HINT: &str = "How many versions this cast will produce. Each starts from the same sealed base and only diverges after the Press. Locked in when you take the plate.";
pub const TINT_HINT: &str = "The plate: re-color the frame itself. The art under the window keeps its own color.";
pub const AS_PRINTED_LABEL: &str = "As printed";

/// The panel's row keys that are Foundry's, not the picture's.
pub const RUN: &str = "run";
const PLATE_HUE: &str = "plate-hue";
const PLATE_SATURATION: &str = "plate-saturation";
const AS_PRINTED_KEY: &str = "as-printed";
const REDEAL: &str = "redeal";
const REPICK: &str = "repick";
/// The panel's Choose panel art folder…: the window opens the browser.
pub const ART_FOLDER: &str = "art-folder";

/// The plate deal as the window shows it: every plate on the table, or why
/// there are none.
pub struct PlatesView<'a> {
    /// Its words: how many plates, and what one is.
    pub hint: String,
    /// Why there are none, the folder it looked in, and its button.
    pub error: String,
    pub folder: String,
    pub thumbs: Vec<Option<&'a RgbaImage>>,
    pub version: u64,
}

impl Studio {
    /// Foundry, the opening page's second door: the folders checked and
    /// kept as Begin session keeps them, then the commission, on a white
    /// face. The deck chosen isn't passed on: Foundry has its own.
    pub fn open_foundry(&mut self) -> Option<Work> {
        if !self.take_folders() {
            return None;
        }
        self.opening = None;
        self.notice.clear();
        let folder = plates::folder(self.settings_file().as_deref());
        self.foundry = Some(Foundry::new(self.dice.u64(..), folder));
        self.lay_face();
        self.visit(Area::Foundry);
        None
    }

    /// The face back to white at the master's size, with no history.
    fn lay_face(&mut self) {
        let (width, height) = self.foundry.as_ref().map_or(foundry::MASTER, |foundry| foundry.master);
        let mut doc = Document::new(width, height);
        doc.layers.push(Layer::new("ground", RgbaImage::from_pixel(width, height, image::Rgba(GROUND))));
        card::reopen(&mut self.canvas, doc);
        self.sync_tool();
    }

    /// The picture in hand let go, and anything the worker is doing for it
    /// dropped when it comes back.
    fn put_down(&mut self) {
        self.hand = None;
        self.grid = None;
        self.begun = false;
        self.dealt = None;
        self.reading = false;
        self.loading.clear();
        self.pending = None;
        self.stroking = false;
        self.deselected = false;
        self.ticket += 1;
    }

    /// Shift+R in Foundry (`handleRestart`): the cast let go with no
    /// confirm, back to the commission on a white face.
    pub(super) fn recast(&mut self) {
        let Some(old) = self.foundry.take() else { return };
        // A graffiti card in hand is cleaned up, as `handleRestart` cleans
        // up the current card; one already committed has nothing left.
        if let Some(mut hand) = self.hand.take()
            && self.dealt.is_some()
            && !self.committing
            && !self.reviewing
        {
            hand.cleanup(Ctx { canvas: &mut self.canvas, session: &self.session });
        }
        self.committing = false;
        self.reviewing = false;
        self.exporting = false;
        self.exported = None;
        self.put_down();
        self.notice.clear();
        let mut cast = old.cast;
        cast.apply(Action::Restart);
        self.foundry = Some(Foundry { cast, master: old.master, ..Foundry::new(0, old.plates_folder) });
        self.lay_face();
    }

    /// A commission's tile clicked: cast at once, as Zyme Draw's tile does.
    pub fn commission_chosen(&mut self, index: usize) -> Option<Work> {
        let id = commission::all().get(index)?.id;
        self.commissioned(Action::ChooseCommission(id.to_owned()))
    }

    /// "Deal me a commission": the deck decides which face is cast.
    pub fn deal_commission(&mut self) -> Option<Work> {
        self.commissioned(Action::DealCommission)
    }

    fn commissioned(&mut self, action: Action) -> Option<Work> {
        self.notice.clear();
        if !self.foundry.as_mut()?.cast.apply(action) {
            return None;
        }
        self.list_plates()
    }

    /// The whole plates folder on the table, chosen never dealt, its tiles
    /// read on the worker.
    fn list_plates(&mut self) -> Option<Work> {
        let foundry = self.foundry.as_mut()?;
        foundry.plates = plates::list(&foundry.plates_folder);
        let offer = foundry.plates.clone().unwrap_or_default();
        foundry.cast.apply(Action::SetPlateOffer(offer.clone()));
        foundry.plate_thumbs = vec![None; offer.len()];
        foundry.plate_version += 1;
        if offer.is_empty() {
            return None;
        }
        self.ticket += 1;
        Some(Work::Plates { ticket: self.ticket, paths: offer.into_iter().map(|plate| plate.file).collect() })
    }

    /// The plates' tiles, read.
    pub(super) fn plates_read(&mut self, thumbs: Vec<Option<RgbaImage>>) {
        if let Some(foundry) = &mut self.foundry {
            foundry.plate_thumbs = thumbs;
            foundry.plate_version += 1;
        }
    }

    /// A plate on the table clicked: taken, the run fixed, and the plate
    /// read onto the face.
    pub fn plate_taken(&mut self, index: usize) -> Option<Work> {
        let foundry = self.foundry.as_mut()?;
        let plate = foundry.cast.plate_offer().get(index)?.clone();
        if !foundry.cast.apply(Action::TakePlate(plate.id)) {
            return None;
        }
        foundry.mounting = true;
        foundry.mounted = false;
        foundry.tint = AS_PRINTED;
        foundry.plate_thumbs.clear();
        self.ticket += 1;
        Some(Work::Plate { ticket: self.ticket, path: plate.file, size: foundry.master })
    }

    /// The plate read: laid over the face as its topmost layer, as printed,
    /// then the panel's pictures found and twelve dealt.
    pub(super) fn plate_landed(&mut self, pixels: Result<RgbaImage, String>) -> Option<Work> {
        let foundry = self.foundry.as_mut()?;
        foundry.mounting = false;
        match pixels {
            Ok(pixels) => {
                let mut doc = card::take_doc(&mut self.canvas);
                let mut layer = Layer::new(PLATE, pixels);
                layer.props.filter = plates::tint(foundry.tint);
                doc.layers.push(layer);
                card::reopen(&mut self.canvas, doc);
                foundry.mounted = true;
            }
            Err(e) => self.notice = format!("The plate failed to load: {e}"),
        }
        self.find_sources();
        self.deal_panel()
    }

    /// Where the panel's pictures come from now: the panel-art folder, or
    /// the input and output folders.
    fn find_sources(&mut self) {
        let settings = self.settings_file();
        let chosen = panel::folder(settings.as_deref());
        let (input, output, skip) = match &mut self.io {
            Some(io) => {
                io.refresh();
                // A missing input offers nothing, rather than a read error.
                let input = io.input().filter(|input| !input.missing).map(|input| input.folder);
                (input, io.folders().output.clone(), io.config().skipped())
            }
            None => (None, None, Vec::new()),
        };
        let Some(foundry) = &mut self.foundry else { return };
        foundry.sources = panel::sources(chosen.as_deref(), input.as_deref(), output.as_deref(), &skip);
    }

    /// Twelve of the panel's pictures dealt into its grid, the picture's
    /// hand waiting on it; none, and the panel says why.
    fn deal_panel(&mut self) -> Option<Work> {
        let foundry = self.foundry.as_mut()?;
        if !foundry.mounted {
            return None;
        }
        let files = panel::deal(&foundry.sources.files, PANEL_GRID, &mut self.dice);
        let names = files.iter().map(|path| path.to_string_lossy().into_owned()).collect();
        foundry.cast.apply(Action::SetPanelGrid(names));
        let drawn: Vec<Drawn> =
            files.into_iter().map(|path| Drawn { derived_from: path.to_string_lossy().into_owned(), path }).collect();
        foundry.dealt.clone_from(&drawn);
        foundry.dealt_thumbs.clear();
        self.put_down();
        if drawn.is_empty() {
            self.sync_tool();
            return None;
        }
        self.hand = Some(Box::new(Art::new()));
        self.open_grid(drawn, false)
    }

    /// "Re-deal the images", or N with the grid open: a fresh hand from the
    /// same pool, while no picture is under the window.
    pub fn redeal_panel(&mut self) -> Option<Work> {
        if !self.redeals() {
            return None;
        }
        self.deal_panel()
    }

    /// N re-deals the panel grid now: it's up, and nothing's being read.
    pub fn redeals(&self) -> bool {
        self.foundry.as_ref().is_some_and(|foundry| {
            foundry.cast.phase() == Phase::PanelPick
                && foundry.mounted
                && foundry.cast.panel_art().is_none()
                && !self.reading
        })
    }

    /// The panel grid's picture taken (`confirm_grid`): the cast places it,
    /// and the grid's tiles are kept for a put back.
    pub(super) fn panel_taken(&mut self, grid: &Grid, placed: &[String]) {
        let Some(foundry) = &mut self.foundry else { return };
        let Some(file) = placed.first() else { return };
        foundry.cast.apply(Action::PickPanel(file.clone()));
        foundry.dealt_thumbs.clone_from(&grid.thumbs);
    }

    /// "Put it back and re-pick": the picture out from under the plate,
    /// and the same twelve on the table again, none taken.
    pub fn repick(&mut self) -> Option<Work> {
        if !self.begun || self.pressing() || self.foundry.as_ref().and_then(|f| f.cast.panel_art()).is_none() {
            return None;
        }
        if let Some(mut hand) = self.hand.take() {
            hand.cleanup(Ctx { canvas: &mut self.canvas, session: &self.session });
        }
        let foundry = self.foundry.as_mut()?;
        foundry.cast.apply(Action::RepickPanel);
        let pictures = foundry.dealt.clone();
        let count = pictures.len();
        let mut thumbs = foundry.dealt_thumbs.clone();
        thumbs.resize(count, None);
        self.put_down();
        self.hand = Some(Box::new(Art::new()));
        // A version no tile set before had, so the window makes them again.
        self.grid =
            Some(Grid { pictures, thumbs, version: self.ticket << 8, takes: vec![None; count], opening: false });
        self.sync_tool();
        None
    }

    /// A panel-art folder chosen from the panel: kept, if it can be read,
    /// and a fresh twelve dealt from it.
    pub fn panel_folder_picked(&mut self, chosen: Option<PathBuf>) -> Option<Work> {
        let chosen = chosen?;
        let checked = opening::check(&chosen.display().to_string(), Mode::Read, std::env::home_dir().as_deref());
        match checked {
            Ok(folder) => panel::choose(self.settings_file().as_deref(), &folder),
            Err(e) => {
                if let Some(foundry) = &mut self.foundry {
                    foundry.sources.error = Some(e);
                }
                return None;
            }
        }
        self.find_sources();
        self.redeal_panel()
    }

    /// A plates folder chosen from the plate deal: kept, if it can be read,
    /// and its plates put on the table.
    pub fn plates_folder_picked(&mut self, chosen: Option<PathBuf>) -> Option<Work> {
        let chosen = chosen?;
        if self.foundry.as_ref()?.cast.phase() != Phase::PlateDeal {
            return None;
        }
        let checked = opening::check(&chosen.display().to_string(), Mode::Read, std::env::home_dir().as_deref());
        if let Ok(folder) = &checked {
            plates::choose(self.settings_file().as_deref(), folder);
        }
        let foundry = self.foundry.as_mut()?;
        match checked {
            Ok(folder) => {
                foundry.plates_folder = folder;
                self.list_plates()
            }
            Err(e) => {
                foundry.plates = Err(e);
                None
            }
        }
    }

    /// Foundry's own rows: `Some` with what it asks for when the row was
    /// one, `None` to hand the input on to the picture in hand.
    pub(super) fn cast_control(&mut self, input: Input) -> Option<Option<Work>> {
        let foundry = self.foundry.as_mut()?;
        if self.canvas.pressing() || self.stroking {
            return None;
        }
        match input {
            Input::Choose { key: RUN, option } => {
                let run = i64::from(foundry.cast.run());
                foundry.cast.apply(Action::SetRunSize(if option == 0 { run - 1 } else { run + 1 }));
                Some(None)
            }
            Input::Slide { key: PLATE_HUE, value } => {
                foundry.tint.0 = value;
                self.lay_tint();
                Some(None)
            }
            Input::Slide { key: PLATE_SATURATION, value } => {
                foundry.tint.1 = value;
                self.lay_tint();
                Some(None)
            }
            Input::Release { key: PLATE_HUE | PLATE_SATURATION } => Some(None),
            Input::Choose { key: AS_PRINTED_KEY, .. } => {
                foundry.tint = AS_PRINTED;
                self.lay_tint();
                Some(None)
            }
            Input::Choose { key: REDEAL, .. } => Some(self.redeal_panel()),
            Input::Choose { key: REPICK, .. } => Some(self.repick()),
            _ => None,
        }
    }

    /// The plate's tint laid on its layer, live and in no history, as
    /// Zyme Draw's sits outside the mask brush's undo: always from the
    /// plate as printed, so tints never compound.
    fn lay_tint(&mut self) {
        let Some(foundry) = &self.foundry else { return };
        let filter = plates::tint(foundry.tint);
        let piece = &mut self.canvas.piece;
        let Some(layer) = piece.doc.layers.last_mut().filter(|layer| foundry.mounted && layer.props.name == PLATE)
        else {
            return;
        };
        if layer.props.filter == filter {
            return;
        }
        layer.props.filter = filter;
        let bounds = piece.bounds();
        piece.touch(bounds);
    }

    /// The commission's grid, while it's up: every face that may be cast.
    pub fn commission_view(&self) -> Option<Vec<Commission>> {
        let foundry = self.foundry.as_ref()?;
        (foundry.cast.phase() == Phase::Commission).then(commission::all)
    }

    /// The plate deal, while it's up.
    pub fn plates_view(&self) -> Option<PlatesView<'_>> {
        let foundry = self.foundry.as_ref().filter(|foundry| foundry.cast.phase() == Phase::PlateDeal)?;
        let count = foundry.cast.plate_offer().len();
        let (hint, error, folder) = match &foundry.plates {
            Ok(_) => (
                format!(
                    "The full set of {count} plate{}: choose one. Its frame becomes the card's border art; the white window is where the image will go.",
                    if count == 1 { "" } else { "s" }
                ),
                String::new(),
                String::new(),
            ),
            Err(e) => (String::new(), e.clone(), foundry.plates_folder.display().to_string()),
        };
        Some(PlatesView {
            hint,
            error,
            folder,
            thumbs: foundry.plate_thumbs.iter().map(Option::as_ref).collect(),
            version: foundry.plate_version,
        })
    }

    /// The guide the header's `guide` opens now: Foundry's in a cast.
    pub fn guide_area(&self) -> Area {
        if self.foundry.is_some() { Area::Foundry } else { Area::Session }
    }

    /// The panel beside a cast, as `FoundryPanel.jsx` has it for each step.
    pub(super) fn cast_panel(&self, foundry: &Foundry) -> Panel {
        let mut panel = Panel {
            title: String::new(),
            card: None,
            beats: self.beats,
            name: String::new(),
            lines: Vec::new(),
            controls: Vec::new(),
            choices: Vec::new(),
            primary: String::new(),
            undo: false,
            saved: None,
            saved_note: String::new(),
            layers: Vec::new(),
        };
        match foundry.cast.phase() {
            Phase::Commission => {
                panel.title = COMMISSION_TITLE.to_owned();
                panel.lines.push(Said::hint(COMMISSION_PANEL));
            }
            Phase::PlateDeal => {
                panel.title = PLATE_TITLE.to_owned();
                let name = foundry.cast.commission().map_or("", |commission| commission.name);
                panel.lines.push(Said::hint(format!("Casting {name}. Take one of the dealt plates from the table.")));
                panel.controls.push(Control::Stepper { key: RUN, label: "Run", value: foundry.cast.run(), min: 1 });
                panel.controls.push(Control::Hint(RUN_HINT.to_owned()));
            }
            Phase::PanelPick => {
                panel.title = panel::TITLE.to_owned();
                self.panel_rows(foundry, &mut panel);
                if self.continues() {
                    panel.primary = super::typeset::CONTINUE.to_owned();
                }
            }
            Phase::TypeSetting => self.type_rows(foundry, &mut panel),
            Phase::Working => self.working_rows(foundry, &mut panel),
            Phase::Complete => self.proof_rows(foundry, &mut panel),
        }
        panel
    }

    /// The panel pick's rows: the grid's, the wait, or the picture's tools,
    /// then the plate's tint once it's on the face.
    fn panel_rows(&self, foundry: &Foundry, panel: &mut Panel) {
        let button = |key, label: &str| Control::Button { key, label: label.to_owned() };
        if foundry.mounting {
            panel.lines.push(Said::hint(panel::MOUNTING));
            return;
        }
        if self.reading {
            panel.lines.push(Said::hint(panel::PLACING));
        } else if self.begun && foundry.cast.panel_art().is_some() {
            if let Some(hand) = &self.hand {
                panel.controls = hand.controls(&self.canvas, &self.session);
                panel.undo = hand.undoes();
            }
            panel.controls.push(button(REPICK, panel::REPICK));
        } else {
            panel.controls.push(Control::Hint(panel::PICK_HINT.to_owned()));
            if let Some(e) = &foundry.sources.error {
                panel.lines.push(Said::error(e.as_str()));
            }
            panel.controls.push(button(REDEAL, panel::REDEAL));
            panel.controls.push(Control::Hint(match &foundry.sources.folder {
                Some(folder) => format!("{} {}", panel::ART_FROM, folder.display()),
                None => panel::ART_FROM_FALLBACK.to_owned(),
            }));
            panel.controls.push(button(ART_FOLDER, panel::CHOOSE_FOLDER));
        }
        self.tint_rows(foundry, panel);
    }

    /// The plate's tint, once it's on the face, live until the Press.
    pub(super) fn tint_rows(&self, foundry: &Foundry, panel: &mut Panel) {
        let button = |key, label: &str| Control::Button { key, label: label.to_owned() };
        if foundry.mounted {
            let (hue, saturation) = foundry.tint;
            panel.controls.push(Control::Hint(TINT_HINT.to_owned()));
            panel.controls.push(Control::Slider {
                key: PLATE_HUE,
                label: "Hue",
                value: hue,
                min: -180.0,
                max: 180.0,
                unit: "°",
            });
            panel.controls.push(Control::Slider {
                key: PLATE_SATURATION,
                label: "Saturation",
                value: saturation,
                min: 0.0,
                max: 200.0,
                unit: "%",
            });
            if foundry.tint != AS_PRINTED {
                panel.controls.push(button(AS_PRINTED_KEY, AS_PRINTED_LABEL));
            }
        }
    }
}
