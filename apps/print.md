---
type: app
status: building
priority: unranked
constraint: other
platforms: linux
connects: [distro, app-template, drag-and-drop, files, file-format]
updated: 2026-11-23
---

# Print

*A first pass since [392] (#679). Untried on a printer: see §5.*

## 1. Purpose

**Puts one picture on a sheet of paper and prints it.** A small, independent print centre: find the printers on the network or plugged in, set up the page for the paper in use, put a picture on it, size and place it, choose colour, print. *The machine is a pass-through device: scan in, work, print out (`CONTEXT.md` §2.1).* The author printed pictures from Zyme OS to a Canon Color imageCLASS over the network with `lpr`, no driver installed (23 November 2026), the first real test of the CUPS support shipped in [199] (`core/distro.md`); Print is the window over that.

## 2. Leaning

The whole of this is the author's recommended first pass ([392], #679), which they expect to adjust after trying it: a **[leaning]**, not a ruling.

- **[leaning] An app like the others.** `zyme-print`, on `zyme-app` and Slint's Qt backend through `zyme_app::init` (`CONTEXT.md` §4.5), in both looks, with its Docs page (`docs/print/index.md`) and the glyph `Pr`. It's in `zyme-desktop` (a core app), and its package depends on `cups-client` for the tools it runs.
- **[leaning] CUPS through its command-line tools only** (`src/cups.rs`): `lpstat -e` for the destinations (the queues set up and the driverless printers CUPS has found by itself), `lpstat -p` for each one's state, `lpstat -d` for CUPS's default, `lpoptions -p NAME -l` for what a printer offers, `lp` to print, `lpstat -o NAME` to follow a job and `cancel` to take it back, all with `LC_ALL=C`. *A subprocess, as Settings asks NetworkManager through `nmcli` and Files asks udisks through `udisksctl`: no libcups binding, no IPP client, no web interface.* Every call goes through a small `Run` trait, so the tests use a stand-in and never a real CUPS. Each runs on a thread of its own, its answer coming back to the UI thread, so a slow network printer never holds the window.
- **[leaning] The window** (an executor's choice, following Matte and Shotgun): Open image… and the status line along the top; the sheet in the middle on the dark void (`Theme.pasteboard`), drawn to proportion; a 300 px column on the right with PRINTER, PAPER, PICTURE, PRINT and KEYS, scrolling where the window is shorter. Tight bevel's status rail carries the status line and the printer, paper and orientation.
- **[leaning] Printers.** The list shows each destination's name and whether it's ready (ready, printing, stopped and why, or found and ready, a driverless printer CUPS sets up the first time it's used). A stopped printer takes no page. **Refresh** reads it again. The printer last printed to is kept in `print.json` beside `io.json` (`zyme_io::settings`) and chosen on open; else CUPS's default; else the first. With none, the window says so and what to check: the printer on, on the same network, or plugged in by USB. With no scheduler, it says the printing service isn't running. No adding by address, no driver choice, no queue administration.
- **[leaning] The page.** **Paper:** Letter and A4 always, Letter the default, then the other sizes the chosen printer reports under `PageSize` that Print knows by name (Legal, Executive, Tabloid, A3, A5, A6, B5, Postcard, and any `<w>x<h>` in inches such as `4x6` and `5x7`), from a menu under the paper's button; borderless and custom sizes aren't offered. **Orientation:** portrait or landscape. Changing either fits the picture again, so it never ends up off the sheet.
- **[leaning] The margin** is a quarter inch all round, shown as a faint hairline inset. *CUPS's command-line tools don't report a printer's unprintable area (the PPD's `ImageableArea`, IPP's `media-*-margin-supported`), and a quarter inch is more than nearly every printer needs.* An executor's choice; see §4.
- **[leaning] One picture per page,** in by Open image… (`zyme_app::pick_file`: PNG, JPEG, WebP, and `.zyme` flattened, as Matte and Shotgun read them), a drop (the first file, `core/drag-and-drop.md`, always a copy), or `zyme-print <file>` (the `.desktop` file's `%f`). It's read on a thread; the window shows a copy no longer than 2048 px, and the whole picture is kept for printing.
- **[leaning] Placing it.** Drag anywhere on the picture to move it; drag a corner handle (within 8 px) to scale it, its proportions locked and the opposite corner still, the larger of the two pulls leading. **Fit** puts the whole picture inside the margin, centred, which is how a new picture arrives; **Fill** covers the sheet, margin and all, centred, the rest cropped; **Actual size** is the picture's pixels at 300 per inch, its centre kept; **Centre** centres it inside the margin at its size. The sums are `src/layout.rs`, in inches from the sheet's top-left corner.
- **[leaning] Size in real units:** the printed width and height, to two places in inches or whole millimetres (one switch), and its pixels per inch at that size (per millimetre in millimetres), with a warning in the alarm hue under 150 per inch.
- **[leaning] Printing.** **Colour** or **Black and white**, offered only where the printer's colour mode (`ColorModel` or `print-color-mode`) has both a colour and a grey choice; **Copies** 1 to 99 (− and +); **Quality** the printer's own choices (`cupsPrintQuality`, or IPP's `print-quality` named Draft, Normal and High), its default chosen, or nothing where it reports none.
- **[leaning] The page sent is a PDF** (an executor's choice, `src/pdf.rs`): one page the paper's size, upright as it goes through the printer; a landscape sheet's picture is turned a quarter turn anticlockwise onto it, its top along the paper's left edge, as CUPS's `orientation-requested=4` turns a page. Only the part of the picture on the sheet is written, over white, resampled down to the printer's resolution (`Resolution`'s default, else 300, never past 600) and never up (fewer pixels are written as they are and the PDF scales them), grey for black and white, zlib-compressed. Written by hand, five objects, so no PDF library joins the build. *A picture file would be fitted to the printable area by CUPS's image filters, losing the place and size shown; a PDF page the paper's size, printed without scaling, comes out as drawn.*
- **[leaning] `lp`'s arguments**, held by a test: `-d PRINTER -n COPIES -t NAME -o media=PAPER -o print-scaling=none [-o print-color-mode=color|monochrome] [-o QUALITY=CHOICE] FILE`. `print-scaling=none` keeps the page at its size (CUPS would otherwise shrink a page as big as the paper into the printable area); no orientation is asked for, since the page is already turned, so nothing turns it twice. The temporary PDF is removed once `lp` returns (it has copied it into the spool by then).
- **[leaning] Following the job.** The status line says Sending…, then "waiting in its queue", "Printing on …", the printer's own message where it has stopped (the job still queued), and "Done" once the job leaves the queue (`lpstat -o` every two seconds). **Cancel** shows while the job is queued. One page at a time: Print waits until the last one has left the queue.
- **[leaning] Keys:** Mod + O opens a picture, Mod + P prints. The session opens Print on **Super+R** (an executor's choice, `zyme-settings`' launch binds and `zyme-session`'s `wayfire.ini`): every app in the start menu but Hello has a launch key ([361]), P is Promise's, and R (p*r*int) was free.

## 3. Left out of this pass

Several pictures on a sheet, contact sheets, borders and captions; double-sided; colour profiles; scanning; printer set-up beyond choosing one; printing from inside other apps' menus. Also not built: a typed copy count, arrow-key nudging, a black-and-white preview on the sheet.

## 4. Open questions

- **[open] The real margin.** The quarter inch is assumed. Reading it would need the PPD (`/etc/cups/ppd/NAME.ppd`, not always readable by `user`, and absent for a driverless printer not yet set up) or IPP (`ipptool`, not among the four tools). Worth it only if a quarter inch proves wrong on a real printer.
- **[open] Done or dropped.** A job that leaves the queue reads as Done, whether it printed or CUPS aborted it. `lpstat -W completed` would tell them apart if it matters.
- **[open] A remembered paper.** Letter is chosen on every open; the last paper used could be kept beside the printer.

## 5. Tried

**No printer was available to the executor.** Everything was checked headless: the layout sums (Fit, Fill, Actual size, Centre, corner scaling, inches and millimetres, the under-150 warning), the parsing of `lpstat` and `lpoptions` output, `lp`'s exact arguments, the job's states, the PDF's page size, placement, rotation and pixels, and the window through `zyme_app::testing::assert_fits_at_minimum` in both looks. **The CUPS fixtures were written by hand from the man pages and CUPS's English messages, not captured from a real printer.**

Owed to the author, on a real printer in a booted session:

- The sheet comes out at the size and place shown: a picture at Actual size measures its pixels over 300 in inches; Fit leaves the margin white; Fill's crop matches the screen. Portrait and landscape, Letter and A4.
- Whether a quarter-inch margin is right for the Canon (nothing printable lost at Fit).
- Colour and Black and white both honoured; copies; quality where offered.
- The printer list: the Canon found by itself, its state; the status line following a job to Done; Cancel while queued; a stopped printer's message.
- What `lpstat -e`, `lpstat -p` and `lpoptions -l` actually print for the Canon, to check the fixtures.
