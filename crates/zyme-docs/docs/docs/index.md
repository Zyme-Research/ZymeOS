# Docs

Docs is where Zyme explains itself. Every app, and in time every part of the desktop, ships a few pages here, written for people: what it is for, how to start, its keys. It works offline; nothing is fetched.

## Starting

Open **Docs** from the start menu, or run `zyme-docs` in a [Terminal](terminal). Give it a page to open at: `zyme-docs z` opens Z's page, and `zyme-docs z/brush` would open the page `brush` under Z. A page that isn't there opens the list and says so.

## Using it

- The list on the left holds every page installed, grouped by app. Each group's name opens that app's own page; the pages under it open theirs.
- Type in **FIND** to narrow the list to pages whose title holds what you typed.
- A link in a page opens the page it names.
- Each time Docs is started it opens a window of its own.

## Keys

- `Ctrl + F` puts the caret in FIND.
- `Enter` in FIND hands the keys back to the window.

## Writing a page

A page is a Markdown file a package installs as `/usr/share/zyme/docs/<group>/<page>.md`. Its first heading is its title, and `<group>/index.md` is the group's own page. Headings, paragraphs, lists, **bold**, *italic*, `inline code`, code blocks, pictures beside the page and links to other pages are shown. A link names a page the way `zyme-docs` does:

```
See [Files](files) and [Z's brushes](z/brush).
```
