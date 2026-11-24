//! What the window shows and does, with no window: the printers and the
//! one chosen, the sheet, the picture on it, the print options and the job
//! being followed (`apps/print.md` §2). CUPS's answers arrive here from
//! the window's threads ([`Studio::listed`], [`Studio::asked`],
//! [`Studio::sent`], [`Studio::heard`]); nothing here runs a tool.

use std::path::PathBuf;
use std::sync::Arc;

use image::RgbaImage;

use crate::cups::{Capabilities, Job, Order, Printer};
use crate::layout::{self, Corner, Orientation, Paper, Rect, Sheet, Units};

/// The picture on the sheet.
#[derive(Clone, Debug)]
pub struct Picture {
    /// Its file name, the job's title.
    pub name: String,
    pub pixels: Arc<RgbaImage>,
}

impl Picture {
    pub fn size(&self) -> (u32, u32) {
        self.pixels.dimensions()
    }
}

/// What a press on the sheet took hold of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grab {
    Move,
    Corner(Corner),
}

/// Where the last page sent is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Progress {
    /// Being rendered and handed to `lp`.
    Sending,
    Queued,
    Printing,
    /// Queued, the printer stopped, with what it said.
    Held(String),
    Done,
    Cancelled,
    Failed(String),
}

/// The last page sent, and where it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sent {
    pub printer: String,
    /// CUPS's id for it, once `lp` gave one.
    pub id: Option<String>,
    pub progress: Progress,
    /// Cancel was asked for.
    pub cancelling: bool,
}

#[derive(Debug)]
pub struct Studio {
    pub printers: Vec<Printer>,
    /// The printer chosen, by name.
    pub printer: Option<String>,
    /// The printer last printed to, from `print.json`: chosen on open when
    /// CUPS lists it.
    pub remembered: Option<String>,
    /// The list is being read.
    pub listing: bool,
    /// Why the list couldn't be read.
    pub list_error: Option<String>,
    /// What the chosen printer offers, and whether it's being asked.
    pub caps: Capabilities,
    pub asking: bool,
    /// `caps` is the chosen printer's own answer.
    known: bool,
    pub papers: Vec<Paper>,
    pub paper: usize,
    pub orientation: Orientation,
    pub units: Units,
    pub picture: Option<Picture>,
    /// Where the picture is on the sheet.
    pub place: Rect,
    /// What a press took hold of, and the picture as it was then.
    held: Option<(Grab, Rect)>,
    /// Colour rather than black and white, where the printer offers both.
    pub colour: bool,
    pub copies: u32,
    /// The quality choice, where the printer has some.
    pub quality: Option<String>,
    pub sent: Option<Sent>,
    /// A job's progress is being asked for.
    pub polling: bool,
    pub status: String,
}

impl Studio {
    pub fn new(remembered: Option<String>) -> Studio {
        Studio {
            printers: Vec::new(),
            printer: None,
            remembered,
            listing: false,
            list_error: None,
            caps: Capabilities { dpi: crate::cups::DPI, ..Capabilities::default() },
            asking: false,
            known: false,
            papers: layout::offered(&[]),
            paper: 0,
            orientation: Orientation::Portrait,
            units: Units::Inches,
            picture: None,
            place: Rect::default(),
            held: None,
            colour: true,
            copies: 1,
            quality: None,
            sent: None,
            polling: false,
            status: String::new(),
        }
    }

    /// The sheet as shown.
    pub fn sheet(&self) -> Sheet {
        Sheet::new(&self.papers[self.paper.min(self.papers.len() - 1)], self.orientation)
    }

    pub fn paper(&self) -> &Paper {
        &self.papers[self.paper.min(self.papers.len() - 1)]
    }

    pub fn chosen(&self) -> Option<&Printer> {
        let name = self.printer.as_deref()?;
        self.printers.iter().find(|printer| printer.name == name)
    }

    /// CUPS's list came back. The printer to ask about, if one is chosen:
    /// the one already chosen if it's still listed, else the one last
    /// printed to, else CUPS's default, else the first.
    pub fn listed(&mut self, listed: Result<(Vec<Printer>, Option<String>), String>) -> Option<String> {
        self.listing = false;
        let (printers, default) = match listed {
            Ok(listed) => {
                self.list_error = None;
                listed
            }
            Err(e) => {
                self.list_error = Some(e);
                (Vec::new(), None)
            }
        };
        self.printers = printers;
        let has = |name: &Option<String>| {
            name.as_ref().filter(|name| self.printers.iter().any(|printer| &printer.name == *name)).cloned()
        };
        let pick = has(&self.printer)
            .or_else(|| has(&self.remembered))
            .or_else(|| has(&default))
            .or_else(|| self.printers.first().map(|printer| printer.name.clone()));
        let unchanged = pick == self.printer && self.known;
        self.printer = pick;
        if self.printer.is_none() {
            self.forget_caps();
        }
        match &self.printer {
            Some(_) if unchanged => None,
            Some(name) => {
                self.asking = true;
                Some(name.clone())
            }
            None => None,
        }
    }

    /// A printer chosen from the list: its name, to ask what it offers.
    pub fn choose(&mut self, index: usize) -> Option<String> {
        let name = self.printers.get(index)?.name.clone();
        if self.printer.as_ref() == Some(&name) {
            return None;
        }
        self.printer = Some(name.clone());
        self.forget_caps();
        self.asking = true;
        Some(name)
    }

    /// Back to what any printer offers: Letter and A4, no choices.
    fn forget_caps(&mut self) {
        self.caps = Capabilities { dpi: crate::cups::DPI, ..Capabilities::default() };
        self.known = false;
        self.quality = None;
        self.set_papers(layout::offered(&[]));
    }

    /// What `printer` offers came back. Ignored if another has been chosen
    /// since.
    pub fn asked(&mut self, printer: &str, caps: Result<Capabilities, String>) {
        if self.printer.as_deref() != Some(printer) {
            return;
        }
        self.asking = false;
        match caps {
            Ok(caps) => {
                self.set_papers(layout::offered(&caps.papers));
                self.quality =
                    caps.quality.as_ref().and_then(|q| q.default.clone().or_else(|| q.choices.first().cloned()));
                self.caps = caps;
                self.known = true;
            }
            Err(e) => self.status = format!("Couldn't ask {printer} what it offers: {e}"),
        }
    }

    /// New papers, the one chosen kept if it's still among them (else
    /// Letter, the first); the picture fitted again if the sheet changed.
    fn set_papers(&mut self, papers: Vec<Paper>) {
        let before = self.paper().clone();
        self.paper = papers
            .iter()
            .position(|paper| paper.name.eq_ignore_ascii_case(&before.name) || paper.label == before.label)
            .unwrap_or(0);
        self.papers = papers;
        if self.paper().width != before.width || self.paper().height != before.height {
            self.refit();
        }
    }

    /// A paper chosen, by its name.
    pub fn set_paper(&mut self, name: &str) {
        if let Some(index) = self.papers.iter().position(|paper| paper.name == name)
            && index != self.paper
        {
            self.paper = index;
            self.refit();
        }
    }

    pub fn set_orientation(&mut self, orientation: Orientation) {
        if orientation != self.orientation {
            self.orientation = orientation;
            self.refit();
        }
    }

    /// The sheet changed: the picture is fitted to it again, so it never
    /// ends up off the paper.
    fn refit(&mut self) {
        if let Some(picture) = &self.picture {
            self.place = layout::fit(&self.sheet(), picture.size());
        }
    }

    /// A picture arrives: at Fit, centred.
    pub fn take(&mut self, picture: Picture) {
        self.place = layout::fit(&self.sheet(), picture.size());
        self.status = format!("{} · {} × {} pixels", picture.name, picture.size().0, picture.size().1);
        self.picture = Some(picture);
    }

    pub fn fit(&mut self) {
        if let Some(picture) = &self.picture {
            self.place = layout::fit(&self.sheet(), picture.size());
        }
    }

    pub fn fill(&mut self) {
        if let Some(picture) = &self.picture {
            self.place = layout::fill(&self.sheet(), picture.size());
        }
    }

    pub fn actual(&mut self) {
        if let Some(picture) = &self.picture {
            self.place = layout::actual(picture.size(), &self.place);
        }
    }

    pub fn centre(&mut self) {
        if self.picture.is_some() {
            self.place = layout::centre(&self.sheet(), &self.place);
        }
    }

    /// A press at (`x`, `y`) inches on the sheet: a corner handle within
    /// `reach` of it, else the picture under it, else nothing.
    pub fn grab(&mut self, x: f64, y: f64, reach: f64) -> Option<Grab> {
        self.picture.as_ref()?;
        let place = self.place;
        let near = |corner: &Corner| {
            let (cx, cy) = corner.of(&place);
            (cx - x).abs() <= reach && (cy - y).abs() <= reach
        };
        let grab = Corner::ALL.iter().find(|corner| near(corner)).map(|corner| Grab::Corner(*corner)).or_else(|| {
            (x >= place.x && x <= place.x + place.width && y >= place.y && y <= place.y + place.height)
                .then_some(Grab::Move)
        });
        self.held = grab.map(|grab| (grab, place));
        grab
    }

    /// The pointer `dx`, `dy` inches from where it was pressed.
    pub fn drag(&mut self, dx: f64, dy: f64) {
        let Some((grab, held)) = self.held else { return };
        self.place = match grab {
            Grab::Move => layout::moved(&held, dx, dy),
            Grab::Corner(corner) => layout::resized(&held, corner, dx, dy),
        };
    }

    pub fn release(&mut self) {
        self.held = None;
    }

    pub fn set_copies(&mut self, copies: i64) {
        self.copies = copies.clamp(1, 99) as u32;
    }

    /// Whether a page is on its way or in the queue: Print waits for it.
    pub fn busy(&self) -> bool {
        self.sent.as_ref().is_some_and(|sent| {
            matches!(sent.progress, Progress::Sending | Progress::Queued | Progress::Printing | Progress::Held(_))
        })
    }

    /// Whether the job is in CUPS's queue, to follow and to cancel.
    pub fn following(&self) -> Option<(&str, &str)> {
        let sent = self.sent.as_ref()?;
        let id = sent.id.as_deref()?;
        matches!(sent.progress, Progress::Queued | Progress::Printing | Progress::Held(_))
            .then_some((sent.printer.as_str(), id))
    }

    pub fn can_print(&self) -> bool {
        self.picture.is_some()
            && self.chosen().is_some_and(|printer| printer.state.ready())
            && !self.asking
            && !self.busy()
    }

    /// The order for what's shown, `file` the page to be written, and the
    /// sent job started. `None` if Print can't now.
    pub fn send(&mut self, file: PathBuf) -> Option<Order> {
        if !self.can_print() {
            return None;
        }
        let picture = self.picture.as_ref()?;
        let printer = self.printer.clone()?;
        let order = Order {
            printer: printer.clone(),
            title: picture.name.clone(),
            file,
            paper: self.paper().name.clone(),
            colour: self.caps.colour.then_some(self.colour),
            copies: self.copies,
            quality: self.caps.quality.as_ref().zip(self.quality.as_ref()).map(|(q, c)| (q.key.clone(), c.clone())),
        };
        self.status = format!("Sending to {printer}…");
        self.sent = Some(Sent { printer, id: None, progress: Progress::Sending, cancelling: false });
        Some(order)
    }

    /// Whether to render in grey: black and white chosen where it's offered.
    pub fn grey(&self) -> bool {
        self.caps.colour && !self.colour
    }

    /// `lp` answered: the job's id, or why not.
    pub fn sent(&mut self, result: Result<String, String>) {
        let Some(sent) = &mut self.sent else { return };
        match result {
            Ok(id) => {
                sent.id = Some(id);
                sent.progress = Progress::Queued;
            }
            Err(e) => sent.progress = Progress::Failed(e),
        }
        self.status = progress_words(sent);
    }

    /// Where the job is, from `lpstat`. A failed ask leaves it as it was.
    pub fn heard(&mut self, job: Result<Job, String>) {
        self.polling = false;
        let (Some(sent), Ok(job)) = (&mut self.sent, job) else { return };
        if sent.id.is_none() {
            return;
        }
        sent.progress = match job {
            Job::Queued => Progress::Queued,
            Job::Printing => Progress::Printing,
            Job::Held(why) => Progress::Held(why),
            Job::Gone if sent.cancelling => Progress::Cancelled,
            Job::Gone => Progress::Done,
        };
        self.status = progress_words(sent);
    }

    /// Cancel asked for: the job's id, to hand to `cancel`.
    pub fn cancel(&mut self) -> Option<String> {
        let id = self.following()?.1.to_owned();
        if let Some(sent) = &mut self.sent {
            sent.cancelling = true;
        }
        self.status = "Cancelling…".to_owned();
        Some(id)
    }

    /// `cancel` answered.
    pub fn cancelled(&mut self, result: Result<(), String>) {
        let Some(sent) = &mut self.sent else { return };
        match result {
            Ok(()) => {
                sent.progress = Progress::Cancelled;
                self.status = "Cancelled.".to_owned();
            }
            Err(e) => {
                sent.cancelling = false;
                self.status = format!("Couldn't cancel: {e}");
            }
        }
    }
}

/// The status line for a page sent.
pub fn progress_words(sent: &Sent) -> String {
    let printer = &sent.printer;
    match &sent.progress {
        Progress::Sending => format!("Sending to {printer}…"),
        Progress::Queued => format!("Sent to {printer}: waiting in its queue."),
        Progress::Printing => format!("Printing on {printer}…"),
        Progress::Held(why) if why.is_empty() => format!("{printer} has stopped; the page waits in its queue."),
        Progress::Held(why) => format!("{printer} has stopped: {why}"),
        Progress::Done => format!("Done: printed on {printer}."),
        Progress::Cancelled => "Cancelled.".to_owned(),
        Progress::Failed(e) => format!("Couldn't print: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use image::Rgba;

    use super::*;
    use crate::cups::{Choices, State};

    fn printer(name: &str, state: State) -> Printer {
        Printer { name: name.to_owned(), state }
    }

    fn picture(w: u32, h: u32) -> Picture {
        Picture { name: "harbour.png".to_owned(), pixels: Arc::new(RgbaImage::from_pixel(w, h, Rgba([0, 0, 0, 255]))) }
    }

    fn caps() -> Capabilities {
        Capabilities {
            papers: ["A4", "Letter", "4x6"].iter().map(|s| (*s).to_owned()).collect(),
            colour: true,
            quality: Some(Choices {
                key: "cupsPrintQuality".to_owned(),
                choices: vec!["Draft".to_owned(), "Normal".to_owned(), "High".to_owned()],
                default: Some("Normal".to_owned()),
            }),
            dpi: 600.0,
        }
    }

    /// A studio with two printers listed, `Office` chosen and asked.
    fn ready() -> Studio {
        let mut studio = Studio::new(None);
        let ask = studio.listed(Ok((
            vec![printer("Canon", State::Ready), printer("Office", State::Found)],
            Some("Office".to_owned()),
        )));
        assert_eq!(ask.as_deref(), Some("Office"));
        studio.asked("Office", Ok(caps()));
        studio
    }

    #[test]
    fn the_printer_last_used_is_chosen_over_cups_default() {
        let mut studio = Studio::new(Some("Canon".to_owned()));
        let ask = studio.listed(Ok((
            vec![printer("Canon", State::Ready), printer("Office", State::Ready)],
            Some("Office".to_owned()),
        )));
        assert_eq!(ask.as_deref(), Some("Canon"));
        // One no longer listed falls back to the default, then the first.
        let mut studio = Studio::new(Some("Gone".to_owned()));
        assert_eq!(studio.listed(Ok((vec![printer("Canon", State::Ready)], None))).as_deref(), Some("Canon"));
        // A refresh keeps the chosen one and asks nothing again.
        let mut studio = ready();
        assert_eq!(studio.listed(Ok((vec![printer("Office", State::Ready)], None))), None);
        assert_eq!(studio.printer.as_deref(), Some("Office"));
    }

    #[test]
    fn no_printers_leaves_letter_and_a4_and_nothing_to_print_to() {
        let mut studio = Studio::new(None);
        assert_eq!(studio.listed(Ok((Vec::new(), None))), None);
        studio.take(picture(300, 200));
        assert_eq!(studio.papers.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Letter", "A4"]);
        assert!(!studio.can_print());
        assert_eq!(studio.send(PathBuf::from("/tmp/page.pdf")), None);
    }

    #[test]
    fn a_printers_papers_are_offered_letter_kept_and_its_quality_defaulted() {
        let studio = ready();
        assert_eq!(studio.papers.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Letter", "A4", "4x6"]);
        assert_eq!(studio.paper().name, "Letter");
        assert_eq!(studio.quality.as_deref(), Some("Normal"));
        // An answer about a printer no longer chosen is ignored.
        let mut studio = ready();
        assert_eq!(studio.choose(0).as_deref(), Some("Canon"));
        studio.asked("Office", Ok(Capabilities::default()));
        assert!(studio.asking);
    }

    #[test]
    fn a_new_picture_arrives_at_fit_and_follows_the_sheet() {
        let mut studio = ready();
        studio.take(picture(3000, 2000));
        assert_eq!(studio.place, layout::fit(&studio.sheet(), (3000, 2000)));
        studio.set_orientation(Orientation::Landscape);
        assert_eq!(studio.place, layout::fit(&studio.sheet(), (3000, 2000)));
        assert_eq!(studio.place.width, 10.5, "landscape Letter's printable width");
        studio.set_paper("4x6");
        assert_eq!(studio.sheet().width, 6.0);
    }

    #[test]
    fn a_press_takes_a_corner_before_the_picture_and_a_drag_follows_it() {
        let mut studio = ready();
        studio.take(picture(400, 200));
        studio.place = Rect { x: 1.0, y: 1.0, width: 4.0, height: 2.0 };
        assert_eq!(studio.grab(5.05, 3.0, 0.1), Some(Grab::Corner(Corner::BottomRight)));
        studio.drag(2.0, 0.0);
        assert_eq!(studio.place, Rect { x: 1.0, y: 1.0, width: 6.0, height: 3.0 });
        studio.release();
        assert_eq!(studio.grab(2.0, 2.0, 0.1), Some(Grab::Move));
        studio.drag(1.0, -0.5);
        assert_eq!(studio.place, Rect { x: 2.0, y: 0.5, width: 6.0, height: 3.0 });
        assert_eq!(studio.grab(8.4, 10.9, 0.1), None, "off the picture");
        studio.drag(1.0, 1.0);
        assert_eq!(studio.place.x, 2.0, "nothing held, nothing moves");
    }

    #[test]
    fn print_orders_what_is_shown_and_follows_the_job_to_done() {
        let mut studio = ready();
        studio.take(picture(1200, 1800));
        studio.colour = false;
        studio.set_copies(3);
        studio.quality = Some("High".to_owned());
        assert!(studio.can_print());
        let order = studio.send(PathBuf::from("/tmp/page.pdf")).expect("an order");
        assert_eq!(
            order,
            Order {
                printer: "Office".to_owned(),
                title: "harbour.png".to_owned(),
                file: PathBuf::from("/tmp/page.pdf"),
                paper: "Letter".to_owned(),
                colour: Some(false),
                copies: 3,
                quality: Some(("cupsPrintQuality".to_owned(), "High".to_owned())),
            }
        );
        assert!(studio.grey());
        assert!(!studio.can_print(), "one page at a time");
        assert_eq!(studio.status, "Sending to Office…");
        studio.sent(Ok("Office-7".to_owned()));
        assert_eq!(studio.following(), Some(("Office", "Office-7")));
        assert_eq!(studio.status, "Sent to Office: waiting in its queue.");
        studio.heard(Ok(Job::Printing));
        assert_eq!(studio.status, "Printing on Office…");
        studio.heard(Ok(Job::Held("Paper jam".to_owned())));
        assert_eq!(studio.status, "Office has stopped: Paper jam");
        studio.heard(Err("lpstat: busy".to_owned()));
        assert_eq!(studio.status, "Office has stopped: Paper jam", "a failed ask changes nothing");
        studio.heard(Ok(Job::Gone));
        assert_eq!(studio.status, "Done: printed on Office.");
        assert_eq!(studio.following(), None);
        assert!(studio.can_print());
    }

    #[test]
    fn a_refused_page_says_why_and_a_cancelled_one_says_so() {
        let mut studio = ready();
        studio.take(picture(10, 10));
        studio.send(PathBuf::from("/tmp/page.pdf"));
        studio.sent(Err("The printer or class does not exist.".to_owned()));
        assert_eq!(studio.status, "Couldn't print: The printer or class does not exist.");
        assert!(studio.can_print());

        studio.send(PathBuf::from("/tmp/page.pdf"));
        studio.sent(Ok("Office-8".to_owned()));
        assert_eq!(studio.cancel().as_deref(), Some("Office-8"));
        // The queue may answer before `cancel` does.
        studio.heard(Ok(Job::Gone));
        assert_eq!(studio.status, "Cancelled.");
        assert_eq!(studio.cancel(), None, "nothing left to cancel");
    }

    #[test]
    fn a_stopped_printer_takes_no_page_and_colour_is_only_offered_where_both_are() {
        let mut studio = Studio::new(None);
        studio.listed(Ok((vec![printer("Old", State::Stopped("Media empty".to_owned()))], None)));
        studio.asked("Old", Ok(Capabilities { colour: false, dpi: 300.0, ..Capabilities::default() }));
        studio.take(picture(10, 10));
        assert!(!studio.can_print());
        studio.printers[0].state = State::Ready;
        let order = studio.send(PathBuf::from("/tmp/page.pdf")).expect("an order");
        assert_eq!(order.colour, None);
        assert_eq!(order.quality, None);
        assert!(!studio.grey());
    }
}
