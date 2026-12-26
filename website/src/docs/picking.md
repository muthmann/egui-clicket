---
title: Picking elements
description: All mouse and keyboard controls for picking elements and areas.
order: 2
---

While you pick, your app sees no clicks and no key presses. Picking a Delete button deletes nothing.

| Action | Effect |
|---|---|
| **Feedback** button or <kbd>Cmd/Ctrl</kbd> <kbd>Shift</kbd> <kbd>F</kbd> | Start or stop picking |
| Click | Pick the highlighted element |
| <kbd>Shift</kbd> and click | Collect several elements for one ticket |
| Drag | Mark an area |
| <kbd>↑</kbd> and <kbd>↓</kbd> | Go to the surrounding or the inner element |
| <kbd>Esc</kbd> | Cancel |

In the dialog:

| Action | Effect |
|---|---|
| <kbd>Enter</kbd> | Save the ticket |
| <kbd>Shift</kbd> <kbd>Enter</kbd> | Start a new line in the comment |
| <kbd>Cmd/Ctrl</kbd> <kbd>Enter</kbd> | Save and pick the next element |

## Menus and other windows

To pick something inside an open menu, use the keyboard shortcut. A click on the Feedback button would
close the menu first.

Elements in other native windows of your app work too. The dialog then opens in the main window.

## Areas

Shapes that your code paints itself, such as a line in a chart, are not elements to egui and cannot be
picked one by one. Drag an area over them. The ticket then holds the area and the elements in it.
