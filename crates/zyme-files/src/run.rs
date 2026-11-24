//! [`run`]: opening the window, for browsing or picking, and printing a
//! picker's choice.

use crate::*;

pub(crate) fn run(options: Options) -> Result<ExitCode, slint::PlatformError> {
    zyme_app::init(env!("CARGO_PKG_NAME"))?;
    let app = App::new()?;
    // The theme, before the window shows and whenever Settings changes it
    // (`zyme_app::theme`).
    zyme_app::theme::follow(&app, |app, ground| app.global::<Theme>().set_ground(ground));
    // And the windows' transparency, the same way (`zyme_app::transparency`).
    zyme_app::transparency::follow(&app, |app, opacity| app.global::<Theme>().set_windows_opacity(opacity));

    let choosing = options.picking || options.saving;
    let picking = if options.saving {
        Some(Pick::Save(options.extensions.first().cloned()))
    } else {
        options.picking.then(|| if options.folder { Pick::Folder } else { Pick::File(options.extensions.clone()) })
    };
    let (send, mut thumbnails) = futures_channel::mpsc::unbounded();
    let (pictures, mut views) = futures_channel::mpsc::unbounded();
    // `~/Zyme` heads the places, is where browsing starts and is every
    // app's default input, so it's made here, as `zyme-session` does at login.
    if !choosing
        && let Some(zyme) = zyme_io::default_input()
        && let Err(err) = std::fs::create_dir_all(&zyme)
    {
        eprintln!("zyme-files: can't make {}: {err}", zyme.display());
    }
    let mut browser = Browser::new(picking, Thumbnailer::new(send.clone()));
    browser.scale = app.window().scale_factor();
    // The large view is for browsing; the pickers stay as they were.
    if !choosing {
        browser.pictures = Some(pictures);
        browser.look = true;
    }
    app.set_separator(std::path::MAIN_SEPARATOR_STR.into());
    if options.saving {
        app.set_picking(true);
        app.set_saving(true);
        app.set_window_title(options.title.as_deref().unwrap_or("Save").into());
        browser.suggested = options.name.clone().unwrap_or_default();
        browser.fill = Some(browser.suggested.clone());
    } else if options.picking {
        app.set_picking(true);
        let fallback = if options.folder { "Choose a folder" } else { "Choose a file" };
        app.set_window_title(options.title.as_deref().unwrap_or(fallback).into());
        let kind =
            options.kind.clone().unwrap_or_else(|| if options.folder { "folder".to_owned() } else { String::new() });
        let label = match (kind.is_empty(), options.extensions.is_empty()) {
            (_, true) => kind,
            (true, false) => options.extensions.join(" "),
            (false, false) => format!("{kind} · {}", options.extensions.join(" ")),
        };
        app.set_pick_kind(label.into());
        if options.folder {
            app.set_pick_label("choose".into());
        }
    }

    let mut panes = Panes::new(browser, send);
    panes.orb = !choosing && orb::installed();
    // The split is remembered only for browsing, and only browsing has TAGS
    // and Pull.
    panes.settings = Settings::path().filter(|_| !choosing);
    let (pulls, mut pulled) = futures_channel::mpsc::unbounded();
    let (metadata, mut read_metadata) = futures_channel::mpsc::unbounded();
    if !choosing {
        panes.inspector.metadata = Some(metadata);
        panes.follow_tags = true;
        panes.tagged.borrow_mut().refresh();
        // The number keys that tag, kept with the person's settings.
        panes.keys = TagKeys::new(zyme_settings::Store::open());
        panes.pull.send = Some(pulls);
        // io.json, followed on the tick: badges, menus, the sidebar's app
        // folders outside ~/Zyme.
        panes.roles.borrow_mut().watch = zyme_io::Config::open().map(Watch::new);
    }
    // The drives plugged in, browsing and picking alike, followed on the
    // tick: a picture can be chosen from a flash drive or saved onto one.
    panes.follow_drives = true;
    panes.drives.poll();
    let remembered = panes.settings.as_deref().and_then(Settings::load);
    if choosing {
        // The pickers show the person's places, but change nothing.
        let stored = Settings::path().as_deref().and_then(Settings::load);
        panes.keep_places(stored.and_then(|settings| settings.places));
    } else {
        panes.recall(remembered.as_ref());
    }
    // `--show-pull` ([341]): on `~/Zyme` unless a path is given, the
    // inspector shown whatever was last chosen, and Pull marked.
    let show_pull = options.show_pull && !choosing;
    let start = if show_pull { options.start.or_else(zyme_io::default_input) } else { options.start };
    panes.open(remembered.as_ref(), options.trash, start, choosing);
    panes.saved = remembered;
    if show_pull {
        panes.inspector.show();
        app.set_info_pull_marked(true);
    }
    panes.present(&app);

    let ctx = Ctx::new(&app, panes);
    wire(&app, &ctx);

    // Pictures read for the large view arrive here, for the pane showing
    // them. Not actions: messages stay, but a failure to read one is said.
    let showing = ctx.clone();
    slint::spawn_local(async move {
        while let Some(view) = std::future::poll_fn(|cx| Pin::new(&mut views).poll_next(cx)).await {
            let Some(app) = showing.app.upgrade() else { return };
            let mut panes = showing.panes.borrow_mut();
            panes.view_done(view);
            panes.present(&app);
        }
    })
    .map_err(|err| slint::PlatformError::Other(err.to_string()))?;

    // What a pull's thread reports arrives here. Not actions: messages stay,
    // but a failure is said.
    let pulling = ctx.clone();
    slint::spawn_local(async move {
        while let Some(event) = std::future::poll_fn(|cx| Pin::new(&mut pulled).poll_next(cx)).await {
            let Some(app) = pulling.app.upgrade() else { return };
            let mut panes = pulling.panes.borrow_mut();
            panes.pull_event(event);
            // A prompt's text lives in the window while it's typed.
            let active = panes.active_mut();
            if active.prompt != Prompt::Closed {
                active.prompt_text = app.get_prompt_text().into();
            }
            panes.present(&app);
        }
    })
    .map_err(|err| slint::PlatformError::Other(err.to_string()))?;

    // A picture's metadata, read on a thread of its own, arrives here for
    // the inspector. Not an action: messages stay.
    let reading = ctx.clone();
    slint::spawn_local(async move {
        while let Some(read) = std::future::poll_fn(|cx| Pin::new(&mut read_metadata).poll_next(cx)).await {
            let Some(app) = reading.app.upgrade() else { return };
            reading.panes.borrow_mut().inspector.metadata_done(read, &app);
        }
    })
    .map_err(|err| slint::PlatformError::Other(err.to_string()))?;

    // Thumbnails arrive from the workers here, on the UI thread, for every
    // pane (each takes those of files it has) and the inspector. They update
    // their rows directly: they aren't actions, so they leave messages be.
    let thumbnailed = ctx.clone();
    slint::spawn_local(async move {
        while let Some(done) = std::future::poll_fn(|cx| Pin::new(&mut thumbnails).poll_next(cx)).await {
            let Some(app) = thumbnailed.app.upgrade() else { return };
            let mut panes = thumbnailed.panes.borrow_mut();
            for pane in &mut panes.panes {
                pane.thumbnail_done(&done);
            }
            panes.inspector.thumbnail_done(&done, &app);
        }
    })
    .map_err(|err| slint::PlatformError::Other(err.to_string()))?;

    // Once a second: a cut or copy made in another Zyme process (Paste
    // follows it), and each pane's folder changing on disk. Neither is an
    // action, so messages stay.
    let watch = Timer::default();
    let watching = ctx.clone();
    watch.start(TimerMode::Repeated, std::time::Duration::from_secs(1), move || {
        let (Some(app), Ok(mut panes)) = (watching.app.upgrade(), watching.panes.try_borrow_mut()) else { return };
        // Not mid-drag: rebuilding the rows would drop the drag with them.
        if app.global::<Drops>().get_active() {
            return;
        }
        if panes.follow_disk() {
            // A prompt's text lives in the window while it's typed: kept, so
            // presenting doesn't put back what it said when it opened.
            let active = panes.active_mut();
            if active.prompt != Prompt::Closed {
                active.prompt_text = app.get_prompt_text().into();
            }
            panes.present(&app);
        } else {
            app.set_can_paste(panes.active().can_paste());
        }
    });

    app.run()?;

    // The picture size is written on the way out, not on every slider step.
    ctx.panes.borrow_mut().remember();
    let picked = ctx.panes.borrow_mut().active_mut().picked.take();
    if !choosing {
        return Ok(ExitCode::SUCCESS);
    }
    let Some(path) = picked else { return Ok(ExitCode::FAILURE) };
    let mut out = std::io::stdout().lock();
    let printed =
        out.write_all(path_bytes(&path).as_ref()).and_then(|()| out.write_all(b"\n")).and_then(|()| out.flush());
    Ok(if printed.is_ok() { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}

/// The path exactly, so a name that isn't UTF-8 still reaches the app.
#[cfg(unix)]
pub(crate) fn path_bytes(path: &Path) -> std::borrow::Cow<'_, [u8]> {
    std::os::unix::ffi::OsStrExt::as_bytes(path.as_os_str()).into()
}

#[cfg(not(unix))]
pub(crate) fn path_bytes(path: &Path) -> std::borrow::Cow<'_, [u8]> {
    path.to_string_lossy().into_owned().into_bytes().into()
}
