# Phosframe – user guide

Phosframe is a screen capture, image editing and documentation tool for Windows 11. Everything happens locally on your computer: no account, no subscription, no telemetry, no built-in generative AI. Nothing is uploaded unless you send it yourself.

> **Formerly called SlipTöff (up to 1.9.8).** On its first start Phosframe takes over the SlipTöff settings and library, and the installer removes the old program. `.sliptoff` projects and `.slipguide` guides still open from the Open dialog (no longer by double-click); once saved, they are written in the Phosframe format and SlipTöff 1.9.8 can no longer open them. For the **portable** version, copy the `Data` folder from the old folder to the new one by hand.

## 1. Installation

### With the installer (`Phosframe_Setup.exe`)
1. Start the installer. The language follows Windows (Hungarian, English, German) and can be switched at the top right.
2. **Location**: "Just for me" (no administrator rights, into your user folder) or "For all users" (Program Files; Windows asks for administrator permission). The folder can be changed.
3. **Options**: Start menu (always), desktop icon, start with Windows (in the notification area, no window), open `.phosframe`/`.phosguide` files with Phosframe. With "For all users" also: the "Phosframe Printer" virtual printer and the Hungarian OCR pack from Windows Update.
4. **Updating**: run the new installer the same way. It asks a running Phosframe to close. Settings, library and captures are kept. If anything fails during the swap, the previous version is restored.

The installer needs no Visual C++ or other runtime.

### Portable (`Phosframe_Portable_x64_<version>.zip`)
Unpack anywhere (also on a USB stick) and run `Phosframe.exe`. Because of the `portable.flag` file all data stays in the `Data\` folder next to the program. No registry entries, file types or autostart.

### Silent installation (administrators)
```
Phosframe_Setup.exe --silent [--per-user | --per-machine] [--dir "C:\Path\Phosframe"] [--tasks assoc,desktop,autostart,printer,ocr] [--lang hu|en|de]
```
`/S` and `/VERYSILENT` work as well. Without `--tasks` only the file types are registered.
Exit codes: 0 ok, 1 error, 2 cancelled, 3 administrator permission refused, 4 Phosframe still running, 5 damaged installer, 6 the folder cannot be used (not empty and not an earlier Phosframe folder, or a per-machine installation outside Program Files).

### Uninstalling
Settings → Apps → Phosframe → Uninstall. You choose whether to keep user data (settings, library database, logs). Captured pictures and videos always stay in their folders.
Silently: `uninstall.exe --uninstall --silent [--purge]`.

## 2. First start

Phosframe also lives in the notification area. Closing the window only hides it; quit from the tray icon menu. Language, theme (dark/light), animations, glow, AS/400 pixel icons and the CRT effect are under **Settings**.

## 3. Capturing

| Mode | Default hotkey |
|---|---|
| Region (with window and object detection) | `Print` |
| Full screen (monitor under the pointer) | `Ctrl+Print` |
| Active window | `Shift+Print` |
| Repeat last region | `Ctrl+Shift+Print` |
| Start/stop video recording | `Ctrl+Shift+R` |

Hotkeys can be changed in Settings. Phosframe tells you when another program already uses one.

- **Region**: drag to select, or click the window or UI element (button, panel) under the pointer. `Shift` selects several areas, fixed sizes are available, `Esc` cancels.
- **Scrolling capture**: long pages and lists. Phosframe scrolls and stitches; sticky headers and footers appear only once.
- **Menus**: open context menus can be captured too.
- **Delay, series, presets**: on the Capture page. Presets are saved modes with their own options and hotkey.
- **Floating panel**: an always-on-top quick capture bar (Settings).
- **Printer capture**: print from any program to "Phosframe Printer" and the pages arrive as pictures. Install the printer in the installer or in Settings (administrator rights).

After a capture the picture opens in the editor. Depending on the options it is also copied to the clipboard and saved to the screenshot folder.

## 4. Image editor

Tools (shortcut in brackets): select (V), smart move (Q), arrow (A), line (L), rectangle (R), ellipse (E), text (T), callout (K), step number (S), stamp (G), highlight (H), magnify (M), pixelate (P), blur (B), redact (X), colour picker (I), crop (C).

- Objects stay editable. You can group, order and align them, and save quick styles. Undo/redo with `Ctrl+Z`/`Ctrl+Y`; the history is on the right.
- **Image panel**:
  - rotate, flip, resize, border, shadow, torn edge, colour correction, capture info;
  - **text recognition (OCR)**: copy text, make it editable, redact personal data with one click (e-mail, phone, IBAN, card numbers, IP, URL, your own patterns);
  - **background removal**;
  - **image processing**: auto crop, simplify, smart move;
  - **combine images**: from a file or the clipboard, stitch with overlap.
- **Smart move** (Q): click a button, icon or text and it becomes a movable picture. Its place is filled from the surroundings. Drag to select a rectangle instead.
- **Simplify**: turns the screenshot into plain boxes and text bars, for documentation where details do not matter. The result is an editable object group.
- **Saving**: project (`.phosframe`, editable later), export to PNG, JPEG, BMP, TIFF, WebP, GIF, AVIF, HEIC (with the Windows HEVC extension) or PDF, copy, or drag into another program.
- **Send**:
  - Word, PowerPoint or Outlook (desktop Office only);
  - Windows share (Teams, Mail, nearby sharing);
  - cloud folders (OneDrive, Dropbox, Google Drive, iCloud);
  - a self-contained HTML page.
- After a crash Phosframe offers to restore unfinished work.

### New tools and features (1.2.0)
- **Pen** (D), **eraser** (U), **curved arrow** (J), **ruler** (Y: distance in pixels, Δx/Δy, angle). Step numbers can also be letters or Roman numerals.
- **Beautify** (Image panel): background, margin, shadow, rounded corners and optionally a 16:9 or square aspect in one click.
- **Read QR codes** in the picture (open the link or copy the text).
- **Pin**: keeps the picture on screen in an always-on-top window. Its right-click menu makes it **click-through**: clicks go to the window below; hold Ctrl+Shift to grab it again.
- **Ruler while selecting**: press **M** on the capture overlay to measure distances in pixels on the frozen screen; M or Esc returns to selecting. The colour picker copies as HEX, RGB or HSL (Settings → Features).
- **Open from the clipboard**: `Ctrl+V` in the main window; in Explorer “Edit with Phosframe” on pictures.
- **Colour picker** (`Ctrl+Alt+C`), **quick panel** after a capture (copy, save, edit, pin, drag out), **file name templates** (e.g. `{app}_{date}_{counter}`, sub-folder `{year}-{month}`), **HDR-correct** captures and **hiding the desktop icons** while capturing.

All of these can be switched on or off in Settings → **Features**.

## 4a. Image viewer

Phosframe also works as an image viewer (Settings → Features → Image viewer). A double-clicked picture opens here, together with the other pictures of its folder.

- **Paging:** ← → (or Space), Home/End, or the thumbnail strip (T).
- **Zoom:** mouse wheel (around the pointer), drag to move, 0 = fit, 1 = 100 %, double-click switches between them.
- **Full screen:** F11 or Enter, leave with Esc. **Slideshow:** S (time per picture in Settings).
- **Rotate, flip:** R / L, H / V. The "⋯" menu saves it into the file without quality loss: JPEG only gets a new orientation tag, a still PNG (without EXIF) the same pixels with all its extra data (text, resolution, colour profile). Other formats cannot be saved this way; export them from the editor.
- **Details and EXIF:** I. **Delete to the Recycle Bin:** Del (with confirmation; on a drive without a Recycle Bin it asks separately before deleting permanently), **rename:** F2, copy or move to a folder, show in folder, **copy to clipboard:** Ctrl+C, **edit:** E.
- **Formats:** PNG, JPEG, GIF (animated), BMP, TIFF, WebP, ICO, TGA, QOI, HDR; with Windows extensions HEIC, AVIF, JPEG XR, JPEG XL, DDS and RAW.
- **Default image viewer:** Settings → Features → "Register as image viewer", then "Set as default…". In Windows Settings choose Phosframe for the file types you want. Explorer's "Edit with Phosframe" still opens the editor.

## 4b. Compact bar
The main window folds into a thin always-on-top bar: the bar button in the title bar or **Ctrl+Alt+B**. Choose its buttons and their order in Settings → Features → Compact bar; what does not fit is in the “…” menu. Drag it by its handle; it snaps to screen edges and remembers its place per monitor. While recording it shows the time, pause, stop and the microphone (click to mute), and the step count while recording steps. It never appears on captures or recordings. Back to the full window: the ⤢ button, a double click on the handle, or Ctrl+Alt+B again. **Profiles** (Pictures, Video, Documenting, your own) switch with the letter at the left end. You can choose the button size, labels, fading while the mouse is elsewhere, hiding while a full-screen program is in front, and a thumbnail of the last capture at the end (click: editor, drag: into another program).

**Windows taskbar:** with the mouse over Phosframe's taskbar button, up to 7 capture buttons appear under the preview; the button's right-click menu (jump list) offers the capture modes, even when Phosframe is not running. While recording, a dot appears on the taskbar button; while exporting, a progress bar. All three can be turned off in the Compact bar settings.

The **notification-area icon** shows a red dot while recording and an amber dot while paused; what a left, middle and double click does can be chosen. Windows 11 hides new icons under ^: drag it onto the taskbar to keep it visible.

### User interface (1.9)
Phosframe remembers the window's size and place. Every button can be reached with Tab and used with Enter or Space. An error message stays until you close it and can be copied with “Copy”. The editor's rarely used tools are under the “…” button, the step recorder's formats in the “Export ▾” menu; both can be switched off under Features.

## 5. Library

Every saved capture appears in the library. Search covers title, application, tags and the text recognised in the pictures. Filter by type, application and time, mark favourites and create collections. Bulk actions: redact personal data, export.

## 6. Video

- **Recording**: region, window or full screen. You can choose frame rate, quality, H.264 or HEVC, system sound and microphone, cursor highlight, click animation and the webcam picture-in-picture (circle or rectangle, green-screen removal).
- During recording a red frame and a control bar are shown; neither appears in the video. Paused parts are left out, and you can draw on the screen while recording.
- **Editor**: trim, split, join, zoom (manual or automatic from the clicks), captions (burnt in or SRT), chapter marks, noise reduction.
- **Crash-safe recording**: recordings are written in parts; after a crash or power loss the Video page offers to recover them. **Keys in the video**: shortcuts (e.g. Ctrl+C, Enter) are shown at the bottom; plain typing is never shown.
- **Export**: MP4, GIF or the current frame as a picture. Videos can also be made from pictures with narration.

## 7. Step recorder (guides)

1. **Start step recording**: the Phosframe window hides and a small bar appears at the top.
2. Do the task. Every left or right click becomes a step, with a screenshot and a text suggested from the clicked element's name. "Add a step now" records a step without a click. Clicks on the bar are ignored.
   Phosframe also follows the keyboard. Typed text is attached to the field it went into; nothing typed into password fields is ever recorded. Shortcuts (e.g. Ctrl+S) become their own steps, and sentences are written per element type, naming the window. Step pictures show only the window used by default (Document → switch).
3. After **Done** you can reorder steps and edit their text and pictures. A picture can be edited in the image editor and then taken back into the step.
4. In the document settings set the title, introduction, template (Classic, Compact, Branded), company name, brand colour, logo and click marking.
5. **Export**: PDF, Word (DOCX), HTML, Markdown, PowerPoint (PPTX), TXT, animated GIF or a short MP4 video (3 s per step). Guides are saved as `.phosguide` files.
   - **Tip / Warning / Note**: a block chosen in the step details, shown as a highlighted box under the step in every export.
   - **Manual…**: joins several saved guides into one document. Each guide becomes a chapter, with a table of contents at the start (with page numbers in the PDF). Chapter titles can be changed in the document settings.
   - While recording, the bar can **discard the last step** after a mis-click.
6. **Text log**: every recording leaves a `.txt` file in the export folder with time, mouse button, application and window, clicked element, position and step text for each click. For video recordings it is saved next to the video with the same name.

## 8. Privacy

- All processing is local: OCR (Windows), text and object recognition, video encoding.
- Data leaves the computer only when you send it, for example to Teams through Windows share, or to a cloud folder that the provider's app syncs.
- A red frame shows when the screen is being recorded.
- Redaction is permanent: on export the pixels of the redacted area are overwritten, not just covered.
- **Keyboard:** during a video recording Phosframe does not watch the keyboard. The text log next to the video contains mouse clicks only and can be switched off (Settings → Features → Click-by-click text log).
- **Step recording:** typed text goes into the steps only when this is switched on (the recorder bar then shows “TYPING”). Text is never recorded from password fields, console windows (ssh, sudo, PowerShell …) or fields whose name suggests a password or PIN, and when in doubt nothing is recorded. Card numbers and IBANs are masked.

## 9. Troubleshooting

- **OCR language**: Settings → Text recognition language: Automatic (best result of the installed Hungarian, German and English packs) or a fixed language. Missing packs can be installed from Settings.
- **Hungarian text is not recognised**: Windows needs its Hungarian OCR pack. Install it from the installer ("For all users") or in an administrator PowerShell: `Add-WindowsCapability -Online -Name "Language.OCR~~~hu-HU~0.0.1.0"`.
- **No HEIC export**: install "HEVC Video Extensions" from the Microsoft Store, or use AVIF instead.
- **Display problems**: Settings → Renderer: OpenGL or DirectX 12, then restart.
- **Logs**: `%LOCALAPPDATA%\Phosframe\logs`; the installer writes `%TEMP%\Phosframe_Setup.log`.
- **Where data lives**: settings in `%APPDATA%\Phosframe\settings.toml`, library and logs in `%LOCALAPPDATA%\Phosframe`. In portable mode everything is in `Data\`.
