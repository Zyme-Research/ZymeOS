//! Docs: the documentation each package ships, read offline.
//!
//! `zyme-docs` opens at Docs' own page, `zyme-docs <group>` or
//! `zyme-docs <group>/<entry>` at that entry; an entry that isn't there
//! opens the list and says so. Where entries are, and what an id is, is
//! `zyme_app::docs`; this app reads them (`library`), cuts a page into
//! blocks (`page`) and shows them.
//!
//! Each call opens a window of its own, even with Docs already open: on
//! Wayland an app can't bring its own window forward without the
//! compositor's say-so, so handing the entry to a window behind others
//! would look like nothing happened.

mod library;
mod page;

use std::cell::RefCell;
use std::process::ExitCode;
use std::rc::Rc;

use slint::{ComponentHandle, ModelRc, StyledText, VecModel};

use library::Entry;
use page::Block as PageBlock;

slint::include_modules!();

/// The page opened with no entry named: Docs' own.
const HOME: &str = "docs/index";

fn main() -> ExitCode {
    let wanted = std::env::args().nth(1);
    match run(wanted.as_deref()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("zyme-docs: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run(wanted: Option<&str>) -> Result<(), slint::PlatformError> {
    zyme_app::init(env!("CARGO_PKG_NAME"))?;
    let app = App::new()?;
    // The theme, before the window shows and whenever Settings changes it
    // (`zyme_app::theme`).
    zyme_app::theme::follow(&app, |app, ground| app.global::<Theme>().set_ground(ground));
    // And the windows' transparency, the same way (`zyme_app::transparency`).
    zyme_app::transparency::follow(&app, |app, opacity| app.global::<Theme>().set_windows_opacity(opacity));
    let docs = Docs::new(library::read(&zyme_app::docs::roots()));
    wire(&app, &docs);
    docs.borrow().open(&app, wanted.unwrap_or(HOME));
    app.run()
}

/// What the window shows: the entries found when it opened.
struct Docs {
    entries: Vec<Entry>,
    filter: String,
}

impl Docs {
    fn new(entries: Vec<Entry>) -> Rc<RefCell<Self>> {
        Rc::new(RefCell::new(Self { entries, filter: String::new() }))
    }

    /// Shows entry `id`, or, when there's no such entry, the list alone and
    /// a line saying so.
    fn open(&self, app: &App, id: &str) {
        self.show_lines(app);
        app.set_page_serial(app.get_page_serial() + 1);
        let Some(entry) = library::find(&self.entries, id) else {
            app.set_current("".into());
            app.set_blocks(ModelRc::default());
            app.set_notice(format!("There's no entry “{}”. Choose one from the list.", id.trim()).into());
            app.set_page_title("".into());
            return;
        };
        let text = std::fs::read_to_string(&entry.path).unwrap_or_default();
        let blocks: Vec<Block> = page::blocks(&text).into_iter().map(|block| to_block(entry, block)).collect();
        app.set_current(entry.id.as_str().into());
        app.set_notice("".into());
        app.set_blocks(ModelRc::new(VecModel::from(blocks)));
        app.set_page_title(entry.title.as_str().into());
    }

    fn show_lines(&self, app: &App) {
        let lines: Vec<Line> = library::lines(&self.entries, &self.filter)
            .into_iter()
            .map(|line| Line { id: line.id.into(), title: line.title.into(), heading: line.heading })
            .collect();
        app.set_lines(ModelRc::new(VecModel::from(lines)));
    }
}

fn wire(app: &App, docs: &Rc<RefCell<Docs>>) {
    let weak = app.as_weak();
    let shared = Rc::clone(docs);
    app.on_open(move |id| {
        if let Some(app) = weak.upgrade() {
            shared.borrow().open(&app, &id);
        }
    });
    let weak = app.as_weak();
    let shared = Rc::clone(docs);
    app.on_link(move |link| {
        // Links name entries; anything else (a web address) goes nowhere,
        // since Docs works offline.
        if let Some(app) = weak.upgrade()
            && zyme_app::docs::normalize(&link).is_some()
        {
            shared.borrow().open(&app, &link);
        }
    });
    let weak = app.as_weak();
    let shared = Rc::clone(docs);
    app.on_filter_edited(move |filter| {
        if let Some(app) = weak.upgrade() {
            let mut docs = shared.borrow_mut();
            docs.filter = filter.into();
            docs.show_lines(&app);
        }
    });
}

/// A page block as the window draws it. Markdown `StyledText` can't take
/// is drawn as plain text rather than lost.
fn to_block(entry: &Entry, block: PageBlock) -> Block {
    let styled = |text: &str| StyledText::from_markdown(text).unwrap_or_else(|_| StyledText::from_plain_text(text));
    match block {
        PageBlock::Heading { level, text } => {
            Block { kind: "heading".into(), level: level.into(), text: styled(&text), ..Block::default() }
        }
        PageBlock::Text(text) => Block { kind: "text".into(), text: styled(&text), ..Block::default() },
        PageBlock::Code(code) => Block { kind: "code".into(), code: code.into(), ..Block::default() },
        PageBlock::Picture { path, alt } => Block {
            kind: "picture".into(),
            picture: slint::Image::load_from_path(&library::picture(&entry.path, &path)).unwrap_or_default(),
            alt: alt.into(),
            ..Block::default()
        },
    }
}

#[cfg(test)]
mod tests;
