# A cutout library

A cutout library is a folder of cutouts: subjects cut out of pictures by [Matte](matte), each a PNG with a transparent background, trimmed to the subject. Each library is a folder of its own in `~/Zyme/cutouts`, named when you export.

## What opens it

It is an ordinary folder: [Files](files) opens it, and [Look](look) shows its pictures. Select a cutout in Files and the inspector shows the picture it was cut from.

## Where it comes from

In Matte, choose **Library** under **EXPORT TO** and give it a name; **Export** writes the kept cutouts there, making the folder if it is missing. From the command line, `zyme-matte --run <file|folder> --library <name>` does the same without a window.
