# Zyme Lite

Zyme Lite makes new pictures from your own. It draws two pictures at random from its input folder, blends them half and half, and lets a diffusion model (Stable Diffusion 1.5 with the LCM LoRA) redraw the mix as one picture, on this machine's processor, with no graphics card and no server. It saves the picture and goes again until you stop it.

A picture takes about ten seconds on a recent laptop, longer on an older one. A blend holds about 5 GB of memory: on a machine with less than 8 GB it may be slow, and below 6 GB it may not run at all, though you can still try.

## The first time

Zyme Lite needs its models, which aren't part of Zyme OS. The first time it opens it asks to download them: seven files, about 4.1 GB, into `~/.local/share/zyme/lite/models`. It needs the network this once. Every file is checked against the one pinned before it is used, and a download stopped or cut off is taken up again where it stopped.

The models come under their own licences: SD 1.5's CreativeML Open RAIL-M, the LCM LoRA's CreativeML Open RAIL++-M and TAESD's MIT. The prompt has a button for each, to read it before you download.

If the files are already there (fetched earlier with `zyme-lite --fetch`, or copied in by hand), Zyme Lite checks them and goes straight to its window.

If the release that holds the files can't be reached, Zyme Lite says so: try again later.

Zyme Lite runs its models on ONNX Runtime, which Zyme OS ships as the `zyme-onnxruntime` package. If that is missing, Zyme Lite says it can't run here and why, and Start stays off until it is installed.

## Using it

Open **Zyme Lite** from the start menu, press `Super + Shift + L`, or run `zyme-lite`.

- **Start** draws two pictures from the input folder (`~/Zyme` at first), blends them and saves the result into the output folder (`~/Lite` at first), then does it again. The last picture made shows on the left, with how many have been made.
- **Stop** finishes the picture in hand, then stops.
- **Threads** is how many of the processor's threads a picture runs on. The default is half the machine's cores, at most 8: past a few, a picture is no quicker, only every core busy. The choice is kept for next time.
- A folder with fewer than two pictures in it is said in words. A file that isn't a picture is passed over, and a picture named with the wrong ending (a JPEG called `.png`) is read by what it is.
- Each picture saved records the two it was made from, so Files' lineage leads back to them.
- **Remove the models…** deletes them from this machine, to free the space. Zyme Lite asks to download them again when you next want them.

The input and output folders are set the way every app's are, in Nodes or from Files.

## From the command line

Zyme Lite also blends without a window:

```
zyme-lite --run <a> <b> | <folder> [--out <folder>] [--seed <n>] [--threads <n>]
zyme-lite --fetch
```

`--run` writes one picture and prints its path; given a folder, it draws two from it. Without ONNX Runtime it says why and stops. `--fetch` downloads the models without opening the window. [Command line](shell/command-line) shows how the tools chain together.

## Keys

- `Ctrl + Return` starts or stops.
- `Esc` closes a licence.
