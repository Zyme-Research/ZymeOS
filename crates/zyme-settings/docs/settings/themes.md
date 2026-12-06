# Themes

A theme is how every Zyme window and the desktop's bars are drawn. Choose one in [Settings](settings) ▸ Background & Themes, under **THEME**: click a card to use it. Open windows change at once; their title bars change when they're opened again.

## The looks

- **Original:** the flat look, thin lines on the colour you chose. The default.
- **Tight bevel:** metal frames, raised buttons, sunken channels and drawn icons.
- **Custom themes:** your own. A custom theme is drawn over the Original window design: Original's layout and sizes, with its frames, title bars, buttons, menus, panels and bars cut from one picture you made. Anything the picture leaves empty is drawn as Original draws it. Windows keep their own title bars under a custom theme, so the title bar's picture shows.

No custom theme comes with Zyme OS: the gallery starts with Original, Tight bevel and **New theme**. Your themes appear between them as you make them.

## Making a custom theme

Click **New theme**, the last card. Z opens on a template: a 1920 × 1200 sheet laid out like a small desktop at twice its size, with each part outlined and named. The bars, title bar, button, start key and task cell are Original's proportions, so what you paint fits them closely:

- **title bar:** the strip across the top of a window, where its name sits.
- **frame:** behind the whole window. Original windows have only a thin edge, so it shows behind a title bar you leave empty.
- **button** and **button pressed:** a button at rest, and held down.
- **menu:** the list that drops from a button or opens on a right-click.
- **panel:** sheets and boxes that float over a window.
- **taskbar:** the bar along the foot of the screen.
- **start key:** the key at the taskbar's left that opens the start menu.
- **task cell:** one window's cell on the taskbar.
- **top bar:** the bar along the top of the screen.
- **app ground:** the middle of a window, behind what the app shows.
- **side left** and **side right:** the panels down a window's sides, such as Files' places.

The outlines and names are on a guides layer. It's there to paint by and is never exported.

Paint each part inside its outline. The corners you paint are kept as they are; the edges and middle stretch to fit, so a frame can be any size. The sheet starts on **Paper**, an off-white layer. Erase Paper, or hide it, wherever you want the part to be see-through: erase a button's corners and it draws with rounded corners over whatever is behind it.

When it's ready, choose **Export as PNG** and save it in `~/Themes`. The file's name is the theme's name, and it appears in the gallery straight away. Its Z piece is kept beside it, so you can go on with it later.

## Edit, Duplicate, Delete, Show in Files

These work on the custom theme you've chosen.

- **Edit** opens it in Z again, to change and export over the same PNG.
- **Duplicate** copies it as "*name* copy" and chooses the copy.
- **Delete** moves one of your own themes, its PNG and its Z piece, to the Trash, after asking. If it was in use, Original takes its place.
- **Show in Files** opens `~/Themes`.

**To share a theme,** share its PNG. Whoever puts it in their own `~/Themes` has it in their gallery.

## Tint

With a custom theme chosen, the colour row reads **TINT**, with a switch.

- **Off** (at first): your theme shows exactly as you made it. The colour only changes fields and lists.
- **On:** your theme's pictures are recoloured toward the colour below, and follow it when you change it. The theme's card in the gallery shows the recoloured version too.

## Text stays readable

Text on a custom theme picks its own ink: dark on light parts, light on dark ones. Where a part is too busy or too mid-toned for either to read well, a soft wash goes behind the text.

## Transparency and blur

**TRANSPARENCY** works the same with every theme: see-through bars and windows, and their blur, apply to custom themes too. Parts you erased in your theme are see-through as well.
