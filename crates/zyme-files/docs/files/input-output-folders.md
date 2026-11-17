# Input and output folders

Some apps read pictures from an **input** folder and save to an **output** folder. [Promise](promise), for one, draws a picture at random from its input, and its Save starts in its output. In Files such a folder carries an `in` or `out` badge after its name; hover the badge to see whose it is.

## What sets them

- In Files, right-click a folder of your own and choose **Use as input for** or **Use as output for**, then the app.
- In an app's own settings.
- In [Nodes](nodes), by dragging a wire between an app and a folder.

They all change the same list, so a change in one shows in the others within a second.

## Where they come from

Every input starts as `~/Zyme` itself, and every output as a folder in your home named after the app (`~/Z`, `~/Promise`). A draw from an input never picks up pictures from another app's output inside it. Folders with a role outside `~/Zyme` are listed in Files' sidebar under the places.
