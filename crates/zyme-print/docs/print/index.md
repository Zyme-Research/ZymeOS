# Print

Print puts one picture on a sheet of paper and sends it to a printer. You choose the printer and the paper, place and size the picture, and what comes out is the sheet as shown: the same place, the same size. It also scans: choose **Scan** at the top and a page on a scanner becomes a picture.

A printer that speaks IPP Everywhere or AirPrint, as most recent ones do, prints without a driver. Print lists the ones on your network, and the ones plugged in by USB, by itself, through CUPS. Scanners are found the same way, through SANE.

## Starting

Open **Print** from the start menu or with `Super + R`, or run `zyme-print`, or `zyme-print <picture>` to start with a picture on the sheet. You see Open image… along the top, the sheet in the middle, and on the right the printers, the paper, the picture's size and the print options.

## Using it

- **Bring a picture in** with Open image…, or drop one from Files or the desktop on the sheet. A `.zyme` piece is flattened. One picture a sheet: a new one takes the old one's place.
- **PRINTER:** click one to use it. Each says whether it's ready. **Refresh** looks again. The printer you last printed to is chosen when Print opens. With none listed, check the printer is on, and on the same network as this machine or plugged in by USB.
- **PAPER:** the button lists the sizes the printer takes, Letter and A4 always among them. Portrait or Landscape turns the sheet. The faint line inside the sheet's edge is the margin, where a printer can't print.
- **PICTURE:** drag it to move it; drag a corner to scale it, its proportions kept. **Fit** puts the whole picture inside the margin, **Fill** covers the sheet (the rest is cropped), **Actual size** prints each pixel at 300 per inch, and **Centre** centres it. A new picture arrives at Fit. Under them are its printed size and its pixels per inch, in inches or millimetres; under 150 per inch it may print soft, and Print says so.
- **PRINT:** Colour or Black and white (where the printer does both), the number of copies, the printer's own quality choices, and **Print**. The line along the top follows the page: sent, printing, done, or what the printer says is wrong. **Cancel** takes it back while it waits.

## Scanning

Choose **Scan** beside the name at the top; **Print** takes you back. Print always opens on Print.

- **SCANNER:** the scanners Print finds by itself: a scanner or a printer with one built in, on your network (eSCL or WSD, as most recent ones are) or plugged in by USB, and any older scanner SANE already knows. Click one to use it; **Refresh** looks again. The scanner you last used is chosen next time. With none listed, check the scanner is on, and on the same network as this machine or plugged in by USB.
- **SCAN:** Colour or Black and white (grey), the resolution from the scanner's own list (300 dpi where it has it), and Flatbed or Feeder, each only where the scanner offers it. **Preview** makes a quick, rough pass of the glass and shows it; **Scan** makes the real one. The line along the top follows it: scanning, done, or what the scanner says is wrong. **Cancel** stops a scan under way.
- **One page a scan.** From the feeder, one sheet is taken. Preview reads the glass only, so it isn't offered with the feeder chosen.
- **SAVED TO:** each scan is a PNG of its own, `scan-` and the date and time it was made, in the folder shown (`~/Print` unless you've changed Print's output folder in Nodes). It's shown in the window once written. **Print this scan** puts it on the sheet in Print mode.

A scanner that needs a driver of its own (some older ones do) isn't set up here: set it up from the Terminal, and once `scanimage -L` lists it, so does Print.

## Keys

- `Ctrl + O` opens a picture (in Print mode).
- `Ctrl + P` prints (in Print mode).
- `Super + R` opens Print from anywhere in the session.
