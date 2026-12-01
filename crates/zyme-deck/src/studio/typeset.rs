//! Foundry's type and the Press at the table ([368]): what
//! `FoundryEditor.jsx` does from "Continue to the type" to the seal.
//! Continue (or Enter, with the picture placed) deals a style pairing and
//! mounts the four slots over the plate (`foundry::setting`), each where
//! the plate last sealed it. A press over a slot takes it before the
//! picture under it (Fabric's `findTarget`, controls first): its body to
//! drag, its corners to size, the description's sides to widen; a press
//! off every slot lets the picture be picked and moved as at the panel,
//! since it stays live until the Press. A double-click edits a slot's
//! text. N deals the faces again, the text and homes kept. The ink
//! inks the slot picked, or every slot.
//!
//! The Press (click-only, as Zyme Draw's) flattens the art and the plate,
//! lays the slots' pictures into the master exactly as the window shows
//! them, keeps that master as the base, and remembers the homes for the
//! plate. The face is then one flat layer, with no history.

#[cfg(test)]
use image::RgbaImage;
use image::imageops;
use zyme_canvas::canvas::HANDLE_REACH;
use zyme_format::{Document, Layer};

use super::{Panel, Said, Studio, Work};
use crate::card::{self, Control, Ctx, Input, Rgb};
use crate::cards;
use crate::foundry::fonts;
use crate::foundry::setting::{self, BONE, Drawn, Grab, INK, Setting, Slot};
use crate::foundry::{Action, Foundry, Phase};

/// `uiText.json`'s `foundry.type`, `foundry.ink` and `foundry.working`.
pub const CONTINUE: &str = "Continue to the type";
pub const TYPE_TITLE: &str = "THE TYPE";
pub const TYPE_HINT: &str = "The type is set: name upper-left, type line upper-right, the description in its box. Double-click a slot to edit its text; drag to nudge, handles to size. The description box resizes to fit the plate's text region.";
pub const REDEAL_FONTS: &str = "Re-deal the fonts";
pub const PRESS_NOTE: &str = "The Press is the point of no return: art, plate, and type flatten to pixels for good. After it, a small deck of cards marks up the sealed face.";
pub const PRESS: &str = "Press: seal the foundation";
const INK_PREFIX: &str = "Ink: applies to";
const ALL_SLOTS: &str = "all slots";
const SELECT_NOTE: &str = "(select a slot on the card to ink it alone)";

/// The type's rows' keys.
pub const REFONT: &str = "refont";
pub const INK_KEY: &str = "ink";
const INK_PRESET: &str = "ink-ink";
const BONE_PRESET: &str = "ink-bone";

/// The type as the window shows it, in master pixels: each slot's picture
/// and where it lies, the slot picked's box and handles, and the slot
/// being edited.
pub struct TypeView<'a> {
    pub drawn: &'a [Drawn],
    pub version: u64,
    pub selected: Option<[f32; 4]>,
    pub handles: Vec<(f32, f32)>,
    pub editing: Option<Editing>,
}

/// A slot being edited: its box, its text as the field shows it (the
/// description's lines broken where the face breaks them), its size in
/// master pixels, its ink, and whether it takes more than one line.
pub struct Editing {
    pub bounds: [f32; 4],
    pub text: String,
    pub size: f32,
    pub ink: Rgb,
    pub lines: bool,
}

impl Studio {
    /// The panel pick's primary, "Continue to the type", may be pressed:
    /// the plate on, the picture placed and landed, no press under way.
    pub fn continues(&self) -> bool {
        self.foundry.as_ref().is_some_and(|foundry| {
            foundry.cast.phase() == Phase::PanelPick
                && foundry.mounted
                && foundry.cast.panel_art().is_some()
                && self.begun
                && !self.reading
                && self.grid.is_none()
                && !self.pressing()
        })
    }

    /// "Continue to the type", or Enter with the picture placed
    /// (`END_PANEL`): not a commit. The picture stays live, on Arrange, and
    /// the type is dealt and set over the plate.
    pub fn continue_to_type(&mut self) -> Option<Work> {
        if !self.continues() {
            return None;
        }
        self.notice.clear();
        // The mask brush is the panel's alone: the picture goes back to
        // Arrange, so a press past the type moves it.
        if let Some(hand) = &mut self.hand {
            hand.update(Ctx { canvas: &mut self.canvas, session: &self.session }, Input::Key('w'));
        }
        // And it's let go: Zyme Draw's picture is never picked by itself
        // (`mountPanelArt` sets no active object), so the type opens with
        // nothing framed until a press picks a slot or the picture.
        self.deselected = true;
        let foundry = self.foundry.as_mut()?;
        foundry.cast.apply(Action::EndPanel);
        foundry.catalog = fonts::catalog(&fonts::shipped());
        self.deal_type();
        self.sync_tool();
        None
    }

    /// The faces dealt, and the slots mounted with them, or, already
    /// mounted, given them (N).
    fn deal_type(&mut self) {
        let settings = self.settings_file();
        let Some(foundry) = &mut self.foundry else { return };
        let Some(pair) = fonts::deal(&foundry.catalog, &mut self.dice) else {
            foundry.type_error = Some("No fonts to set the type in.".to_owned());
            return;
        };
        let loaded = fonts::load(&pair.title).and_then(|title| Ok((title, fonts::load(&pair.body)?)));
        let faces = match loaded {
            Ok(faces) => faces,
            Err(e) => {
                foundry.type_error = Some(e);
                return;
            }
        };
        foundry.type_error = None;
        foundry.cast.apply(Action::SetTypeFonts(pair.clone()));
        match &mut foundry.setting {
            Some(setting) => setting.refont(pair, faces),
            None => {
                let Some(commission) = foundry.cast.commission().copied() else { return };
                let description = match commission.id {
                    cards::CODA => cards::CODA_DESCRIPTION,
                    cards::STASH_RETURN => cards::STASH_RETURN_DESCRIPTION,
                    id => cards::design(id).map_or("", |design| design.description),
                };
                let plate = foundry.cast.plate().map(|plate| plate.id.clone()).unwrap_or_default();
                let learned = setting::learned(settings.as_deref(), &plate);
                foundry.setting = Some(Setting::new(&commission, description, pair, faces, &learned, &mut self.dice));
            }
        }
        redraw(foundry);
    }

    /// N with the type up: the faces dealt again. False when it isn't.
    pub fn refonts(&self) -> bool {
        self.setting_now().is_some_and(|setting| setting.editing.is_none())
    }

    pub fn redeal_fonts(&mut self) -> bool {
        if !self.refonts() {
            return false;
        }
        self.deal_type();
        true
    }

    /// The type, while it's set and the face isn't sealed.
    fn setting_now(&self) -> Option<&Setting> {
        let foundry = self.foundry.as_ref()?;
        (foundry.cast.phase() == Phase::TypeSetting).then_some(foundry.setting.as_ref()).flatten()
    }

    /// The type is being set.
    pub fn setting_type(&self) -> bool {
        self.foundry.as_ref().is_some_and(|foundry| foundry.cast.phase() == Phase::TypeSetting)
    }

    /// A press at (`x`, `y`) in the view, while the type is set: a slot's
    /// handle or body taken, true; off every slot, the slot picked let go
    /// and false, so the press goes on to the picture. An edit under way
    /// ends with any press.
    pub(super) fn type_press(&mut self, x: f32, y: f32) -> bool {
        if !self.setting_type() || self.canvas.hand_out() {
            return false;
        }
        self.end_edit();
        let (cx, cy) = self.canvas.camera.to_canvas(x, y);
        let reach = HANDLE_REACH / self.canvas.camera.zoom();
        let Some(foundry) = &mut self.foundry else { return false };
        let ppf = foundry.ppf();
        let Some(setting) = &mut foundry.setting else { return false };
        let at = (cx / ppf, cy / ppf);
        match setting.hit(at, reach / ppf) {
            Some(grab) => {
                foundry.drag = Some(setting.begin(grab, at));
                // One thing is picked at a time: the picture's handles go.
                self.deselected = true;
                self.sync_tool();
                true
            }
            None => {
                setting.deselect();
                false
            }
        }
    }

    /// A drag's move, while a slot is held. True if one is.
    pub(super) fn type_moved(&mut self, x: f32, y: f32) -> bool {
        let (cx, cy) = self.canvas.camera.to_canvas(x, y);
        let Some(foundry) = &mut self.foundry else { return false };
        let ppf = foundry.ppf();
        let (Some(drag), Some(setting)) = (foundry.drag, &mut foundry.setting) else { return false };
        setting.drag(&drag, (cx / ppf, cy / ppf));
        redraw(foundry);
        true
    }

    /// The press ends. True if it held a slot.
    pub(super) fn type_release(&mut self) -> bool {
        self.foundry.as_mut().is_some_and(|foundry| foundry.drag.take().is_some())
    }

    /// A double-click at (`x`, `y`): the text slot under it edited (the
    /// mark has no text). True if one is.
    pub fn type_double_clicked(&mut self, x: f32, y: f32) -> bool {
        if !self.setting_type() {
            return false;
        }
        let (cx, cy) = self.canvas.camera.to_canvas(x, y);
        let Some(foundry) = &mut self.foundry else { return false };
        let ppf = foundry.ppf();
        let Some(setting) = &mut foundry.setting else { return false };
        let Some(Grab::Body(slot)) = setting.hit((cx / ppf, cy / ppf), 0.0) else { return false };
        if slot == Slot::Mark {
            return false;
        }
        setting.selected = Some(slot);
        setting.editing = Some(slot);
        setting.version += 1;
        redraw(foundry);
        true
    }

    /// The text being edited, as the field holds it, its caret at byte
    /// `caret`: the text kept, its wraps as `setting::SOFT_BREAK`s spaces
    /// again. The caret's byte in the field's text as it's shown now, its
    /// lines wrapped again ([458]).
    pub fn type_edited(&mut self, text: &str, caret: usize) -> usize {
        let Some(foundry) = &mut self.foundry else { return caret };
        let Some(setting) = &mut foundry.setting else { return caret };
        let Some(slot) = setting.editing else { return caret };
        setting.set_text(slot, &setting::plain(text));
        let at = setting::shown_offset(&setting.shown(slot), setting::plain_offset(text, caret));
        redraw(foundry);
        at
    }

    /// The edit ends (Enter on a single line, Esc, a press elsewhere).
    pub fn end_edit(&mut self) -> bool {
        let Some(foundry) = &mut self.foundry else { return false };
        let Some(setting) = &mut foundry.setting else { return false };
        if setting.editing.take().is_none() {
            return false;
        }
        setting.version += 1;
        redraw(foundry);
        true
    }

    /// Esc with a slot picked: let go. True if one was.
    pub(super) fn type_deselect(&mut self) -> bool {
        let Some(foundry) = &mut self.foundry else { return false };
        let Some(setting) = foundry.setting.as_mut().filter(|_| foundry.cast.phase() == Phase::TypeSetting) else {
            return false;
        };
        let done = setting.deselect();
        redraw(foundry);
        done
    }

    /// A slot is picked, for the arranging keys and Esc.
    pub fn slot_picked(&self) -> bool {
        self.setting_now().is_some_and(|setting| setting.selected.is_some())
    }

    /// An arranging key on the slot picked: a nudge in face pixels, or a
    /// scale. A turn isn't the type's. `None` with no slot picked.
    pub(super) fn type_arrange(&mut self, key: super::Arranging) -> Option<bool> {
        if !self.slot_picked() {
            return None;
        }
        let foundry = self.foundry.as_mut()?;
        let setting = foundry.setting.as_mut()?;
        let done = match key {
            super::Arranging::Nudge(dx, dy) => setting.arrange((dx as f32, dy as f32), 1.0),
            super::Arranging::Scale(factor) => setting.arrange((0.0, 0.0), factor),
            super::Arranging::Rotate(_) => false,
        };
        redraw(foundry);
        Some(done)
    }

    /// The ink: the slot picked, or all of them.
    fn ink(&mut self, colour: Rgb) {
        let Some(foundry) = &mut self.foundry else { return };
        let Some(setting) = &mut foundry.setting else { return };
        setting.ink_with(colour);
        redraw(foundry);
    }

    /// The ink's colour row shows: the type is set.
    pub fn inking(&self) -> bool {
        self.setting_now().is_some()
    }

    /// The colour the ink row shows: the slot picked's, or the name's.
    fn ink_shown(setting: &Setting) -> Rgb {
        setting.ink(setting.selected.unwrap_or(Slot::Name))
    }

    /// The type's own rows' inputs.
    pub(super) fn type_control(&mut self, input: Input) -> Option<Option<Work>> {
        if !self.setting_type() {
            return None;
        }
        match input {
            Input::Choose { key: REFONT, .. } => {
                self.redeal_fonts();
                Some(None)
            }
            Input::Choose { key: INK_PRESET, .. } => {
                self.ink(INK);
                Some(None)
            }
            Input::Choose { key: BONE_PRESET, .. } => {
                self.ink(BONE);
                Some(None)
            }
            Input::Colour(colour) => {
                self.ink(colour);
                Some(None)
            }
            // The mask brush's letters are the panel's alone.
            Input::Key(_) => Some(None),
            _ => None,
        }
    }

    /// The Press (`handlePress`): art, plate and type sealed into the
    /// master as one flat layer, the slots laid in exactly as drawn for the
    /// window; the master kept as the base; the homes remembered for the
    /// plate. Click-only. Nothing while a press or an edit is under way.
    pub fn press_foundation(&mut self) -> Option<Work> {
        if !self.setting_type() || self.pressing() || self.foundry.as_ref()?.setting.is_none() {
            return None;
        }
        self.end_edit();
        let settings = self.settings_file();
        let mut face = zyme_format::flatten(&self.canvas.piece.doc);
        let foundry = self.foundry.as_mut()?;
        redraw(foundry);
        for drawn in &foundry.drawn {
            imageops::overlay(&mut face, &drawn.pixels, i64::from(drawn.at.0), i64::from(drawn.at.1));
        }
        if let (Some(setting), Some(plate)) = (&foundry.setting, foundry.cast.plate()) {
            setting::remember(settings.as_deref(), &plate.id, setting.learned());
        }
        foundry.cast.apply(Action::Press);
        foundry.setting = None;
        foundry.drag = None;
        foundry.drawn.clear();
        foundry.base = Some(face.clone());
        let (width, height) = face.dimensions();
        let mut doc = Document::new(width, height);
        doc.layers.push(Layer::new("face", face));
        // The picture and its mask go with the layers they worked: the
        // hand is let go, not cleaned up.
        self.hand = None;
        self.begun = false;
        self.deselected = false;
        card::reopen(&mut self.canvas, doc);
        self.sync_tool();
        None
    }

    /// The panel's primary in a cast: Continue at the panel, the Press at
    /// the type.
    pub(super) fn cast_primary(&mut self) -> Option<Work> {
        if self.continues() {
            return self.continue_to_type();
        }
        if self.proofed() {
            return self.after_proof();
        }
        self.press_foundation()
    }

    /// The type's rows (`FoundryPanel.jsx`'s TYPE_SETTING): its hint, the
    /// faces dealt and their re-deal, the ink, the plate's tint, the note,
    /// and the Press.
    pub(super) fn type_rows(&self, foundry: &Foundry, panel: &mut Panel) {
        panel.title = TYPE_TITLE.to_owned();
        panel.controls.push(Control::Hint(TYPE_HINT.to_owned()));
        if let Some(e) = &foundry.type_error {
            panel.lines.push(Said::error(e.as_str()));
        }
        if let Some(pair) = foundry.cast.type_fonts() {
            panel.controls.push(Control::Hint(format!(
                "Dealt style: {}\ntitle · {}\nbody · {}",
                pair.style, pair.title.name, pair.body.name
            )));
            panel.controls.push(Control::Button { key: REFONT, label: REDEAL_FONTS.to_owned() });
        }
        if let Some(setting) = &foundry.setting {
            let target = match setting.selected {
                Some(slot) => slot.label().to_owned(),
                None => format!("{ALL_SLOTS} {SELECT_NOTE}"),
            };
            panel.controls.push(Control::Hint(format!("{INK_PREFIX} {target}")));
            panel.controls.push(Control::Colour { key: INK_KEY, label: "Ink", value: Self::ink_shown(setting) });
            panel.controls.push(Control::Button { key: INK_PRESET, label: "ink".to_owned() });
            panel.controls.push(Control::Button { key: BONE_PRESET, label: "bone".to_owned() });
        }
        self.tint_rows(foundry, panel);
        panel.controls.push(Control::Hint(PRESS_NOTE.to_owned()));
        if foundry.setting.is_some() && foundry.mounted {
            panel.primary = PRESS.to_owned();
        }
    }

    /// The type for the window, while it's set.
    pub fn type_view(&self) -> Option<TypeView<'_>> {
        let foundry = self.foundry.as_ref()?;
        let setting = self.setting_now()?;
        let ppf = foundry.ppf();
        let master = |[x0, y0, x1, y1]: [f32; 4]| [x0 * ppf, y0 * ppf, x1 * ppf, y1 * ppf];
        let selected = setting.selected.filter(|_| setting.editing.is_none());
        Some(TypeView {
            drawn: &foundry.drawn,
            version: foundry.drawn_version,
            selected: selected.map(|slot| master(setting.bounds(slot))),
            handles: selected.map_or_else(Vec::new, |slot| {
                setting.handles(slot).into_iter().map(|(_, (x, y))| (x * ppf, y * ppf)).collect()
            }),
            editing: setting.editing.map(|slot| Editing {
                bounds: master(setting.bounds(slot)),
                text: setting.shown(slot),
                size: setting.size(slot) * ppf,
                ink: setting.ink(slot),
                lines: slot == Slot::Description,
            }),
        })
    }
}

/// The slots drawn again for the window and the Press, at the master's
/// scale, when they've changed; the slot being edited isn't drawn (the
/// window's field shows it).
fn redraw(foundry: &mut Foundry) {
    let ppf = foundry.ppf();
    let Some(setting) = &foundry.setting else { return };
    if setting.version == foundry.drawn_version {
        return;
    }
    foundry.drawn = Slot::ALL
        .into_iter()
        .filter(|&slot| setting.editing != Some(slot))
        .map(|slot| setting.draw(slot, ppf))
        .collect();
    foundry.drawn_version = setting.version;
}

/// A picture laid over `under`, for the tests' reading of the face.
#[cfg(test)]
pub fn laid(under: &RgbaImage, drawn: &[Drawn]) -> RgbaImage {
    let mut face = under.clone();
    for drawn in drawn {
        imageops::overlay(&mut face, &drawn.pixels, i64::from(drawn.at.0), i64::from(drawn.at.1));
    }
    face
}
