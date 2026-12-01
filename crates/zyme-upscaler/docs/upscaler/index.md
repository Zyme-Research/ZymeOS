# Upscaler

Upscaler makes pictures two or four times bigger, on your machine, with a small neural network (Real-ESRGAN's compact model) that draws in the detail a plain enlargement can't. It runs on the processor, needs no graphics card and no network, and its model comes with Zyme OS.

A picture of about a megapixel takes some twenty seconds on a recent desktop, longer on a laptop. Memory stays low whatever the size, because a picture is worked a tile at a time.

## Using it

Open **Upscaler** from the start menu, press `Super + U`, or run `zyme-upscaler`.

- **Bring pictures in** with Import (a picture at random from the Upscaler's input folder, `~/Zyme` at first), Open image…, Open folder…, or by dropping files and folders on the window. They wait in the grid, each with the size it will become. Open folder… shows the pictures inside a folder as you go, so you can see it's the folder you mean before you choose it.
- **Click** a waiting picture to take it out.
- **Upscale** runs the rest, one after another. The one in hand is marked; each one done shows a square from the middle of its result at full size, the left half the picture as it was, the right half as it became.
- Each result is written into the output folder (`~/Upscaler` at first) as soon as it's done, as a PNG named after the picture with `x2` or `x4`, and records the picture it came from, so Files' lineage leads back to it. A picture that can't be upscaled is marked, and the rest go on.
- **Right-click** a finished picture and choose **Show in output folder** to open Files on the folder its result was written to, with the result selected.
- **Clear** empties the grid once a run is over. Nothing written is touched.

On the right:

- **Scale:** 2× or 4×. 2× is the model's 4× made half the size, so it takes as long.
- **Denoise:** 0 keeps a picture's grain, 1 smooths the most. 0.5 is a middle way.
- **Tile size:** how much of a picture is worked at once. Smaller uses less memory and never changes the result. **Auto** chooses from this machine's memory.

Each Upscale runs at the settings as they are when it's clicked.

A result over 8192 pixels on a side is very large. Before such a run, Upscaler says which pictures, how big they will be and roughly how long they will take, and asks before it goes on.

The status line names the engine. Upscaler runs on ONNX Runtime, which Zyme OS ships as the `zyme-onnxruntime` package. If that is missing, the status line says Upscaler can't run here, and the panel on the right says why.

The input and output folders are set the way every app's are, in Nodes or from Files.

## From the command line

Upscaler also works without a window, for scripts and chains:

```
zyme-upscaler --run <file|folder|-> [--out <folder>] [--scale 2|4] [--denoise <0..1>] [--tile <px>]
```

`-` reads file and folder names from standard input, one a line, so it can follow another tool: `zyme-lite --run … | zyme-upscaler --run -`. Each result's path is printed on its own line. [Command line](shell/command-line) shows how the tools chain together.

## Keys

- `I` imports a picture at random.
- `Ctrl + O` opens a picture, `Ctrl + Shift + O` a folder.
- `Ctrl + Return` upscales what waits.
- `Esc` answers no to the very-large warning.
