# Brush Designer

Brush Designer makes brush tips: greyscale masks that the Blur, Noise and Erase brushes of [Z](z) and [Promise](promise) paint with. A brush starts from a source (noise, a shape or a picture) and runs through a stack of steps that shape it. The brushes you save show up in those apps' **Brushes** menu.

## Starting

Open **Brush Designer** from the start menu, or run `zyme-brush-designer`. In Z or Promise, the last item of the **Brushes** menu, **Open Brush Designer**, opens it too.

You see your brushes on the left (BRUSHES), the mask in the middle, and the brush's stack of steps on the right (STACK). Above the stack, **Mask** and **Dynamics** switch between the two tabs.

## Using it

- **new brush** starts a fresh one; click a brush in the list to open it. The brushes that come with Zyme OS are marked *shipped*.
- **The source** is the first card in the stack: noise, a shape, or an image. For an image, **choose image…** picks one in [Files](files), or drop a picture on the window. **random picture** (or `I`) draws one at random from your input folder, `~/Zyme` unless you changed it in Settings, and makes it the source; the steps already on the stack stay, so pressing it again runs another picture through the same steps. **reroll seed** gives noise a new pattern.
- **ADD A STEP** adds levels, threshold, blur, invert, warp or combine. Each card has its own sliders and choices; the arrows move a step up or down, and × removes it.
- **Dynamics** is how the brush is laid: Spacing, Flow, Size jitter, Scatter, Flow jitter, Angle, Angle jitter and Follow stroke, the same sliders as Z's and Promise's Spacing and Brush Settings. Draw on the black sheet in the middle to try them: the stroke is the brush in white, laid as Z and Promise lay it, and it clears when you let go, so change a slider and draw again. **Size** under TEST SHEET is only for trying; a brush has no size of its own.
- **Name** the brush and **save** it. It is saved into your own brushes, with its dynamics, where Z and Promise find it: choosing it there sets their sliders to what you saved. Closing with changes unsaved asks first.
- To throw away a brush of your own, right-click it in the list and choose **Move to trash**. Shipped brushes can't be deleted.

From the command line, `zyme-brush-designer --render RECIPE.json OUT.zb` makes a brush from a recipe with no window.

## Keys

- `Delete` moves the selected brush of yours to the trash.
- `I` draws a random picture from the input folder as the source, from anywhere in the window except while you are typing the brush's name.
