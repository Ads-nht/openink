# Openink notebook editor: landscape layout spec

Source: `app/src/main/java/io/github/parthkinkar/openink/` (Kotlin/Compose). Values are read from code, not from the design file.
Units: **dp** (Android density-independent px). On Windows treat 1 dp = 1 logical px at 100 % scale and scale the whole thing together.
Page units: **pt** = 1/72 inch. Colours are `0xAARRGGBB` in code; shown here as `#RRGGBB` (alpha noted when not FF).

Landscape = `ToolbarPosition.TOP` (the default, `settings/AppSettings.kt`). Other positions (BOTTOM / LEFT / RIGHT) are not specified here.

---

## 0. Global

| Item | Value | Source |
|---|---|---|
| Bar span (dock height = 40 + 2×6, and chrome top) | **52 dp** | `EditorScreen.kt` `BarSpan` |
| Screen margin around bars | **6 dp** | `TopBars` edge padding |
| Gap between left cluster, dock, right cluster | **12 dp** | `TopBars` (`gap`) |
| Settings bar sits below dock by | **6 dp** | `TopBars` (`optionsY`) |
| Compact mode (clusters fold into a panel button) | when window width **< 1100 dp** | `EditorToolbar.kt`/`EditorScreen.kt` `compactClusters` |
| Page area top inset (stock chrome) | **52 dp** from top of editor pane | `stockChrome` |
| Default settings bar state | **open** (`optionsOpen = true`) | `ToolMemory` |
| Tool on opening a notebook | **Pen** | `ToolMemory` comment |

### 0.1 Layout order (top to bottom)

1. **Tab strip** (only when ≥ 2 notebooks open): 40 dp tall. Above editor.
2. **Top bar row** (`TopBars`, fills width, 6 dp padding all round): `[Left cluster] … [Dock, centred] … [Right cluster]`.
3. **Settings bar** (under the dock, 6 dp gap, centred on dock, clamped between the two clusters).
4. **Page canvas** (starts 52 dp below pane top).
5. **Viewport chip**: bottom-left, 12 dp from corners. Visible only for 5 s after a scroll (or while its menu is open).
6. Side panels (tasks, marks, etc.) hang from the top-right; out of scope.

### 0.2 Colour tokens (`ui/Theme.kt`, `Oi.colors`)

| Token | Light | Dark (`DarkOi`) | Pure black (`BlackOi`) |
|---|---|---|---|
| bg | #F3F4F8 | #101114 | #000000 |
| sidebar | #FFFFFF | #16171B | #000000 |
| card | #FFFFFF | #1C1D22 | #0B0B0D |
| field | #E9EBF1 | #24252C | #1A1B1F |
| desk (library only) | #E7E9F0 | #26272E | #17181C |
| outline | #DCDFE7 | #2D2F37 | #2A2C33 |
| text | #14151A | #EDEEF3 | same as dark |
| textMuted | #5C606E | #9C9FAD | same |
| textFaint | #8B8F9C | #6C6F7C | same |
| primary | #3B5BDB | #8FA3FF | same |
| onPrimary | #FFFFFF | #0D1850 | same |
| primarySoft | #E1E6FF | #262F5E | #1D2550 |
| onPrimarySoft | #1D2E85 | #D9DFFF | same |
| danger | #C62828 | #FF8A80 | same |
| scrim | #5514151A | #A0000000 | same |

Editor-specific colours:
- **Page desk** (behind pages): `surfaceContainerLow` = light UI: **#F3F4F8** (= bg); dark UI: **#16171B** (= sidebar); pure-black UI: **#000000**. Night mode with light UI: **#2B2D32** (`NightMode.DESK`). Night + black paper: **#000000** (`NightMode.BLACK_DESK`).
- **Highlighter ink alpha**: `0x60` = 96/255 (~38 %) on the colour's RGB.
- **Eraser accent** (rubber end, eraser tool icon): **#F08CA0**.
- **Filter-dot warn colour** (tool icon dot when eraser takes tables/pictures/notes): **#F59F00**.
- **Test/preview blue** (eraser/lasso preview rings): **#3B5BDB**.
- **Laser default colour**: **#FF1744**.
- **Page ribbon (bookmark) colour**: **#E03131**.

### 0.3 Text styles (`ui/Theme.kt`, `OiType`; font Inter)

| Style | Font | Size / weight |
|---|---|---|
| `OiType.Label` | Inter Medium | 15 sp (code often overrides to 14.5 / 14 sp) |
| `OiType.Meta` | Inter Normal | 12.5 sp (overridden to 11–11.5 sp in pen menu) |
| `OiType.Caps` | Inter SemiBold | 12 sp, letter-spacing 0.08 em |
| `InterDisplayFamily` SemiBold | Inter Display | 17 sp (card titles) |
| `CardLabelStyle` | Inter SemiBold | 13.5 sp (card labels) |
| `CardRowStyle` | Inter Medium | 13.5 sp |
| `CardHintStyle` | Inter Normal | 12 sp (hints; 11.5 sp in some) |
| `SmallStyle` / `SmallStrong` | Inter Medium / SemiBold | 12 sp |
| `ChipStrong` | Inter SemiBold | 13 sp |
| `ChipText` | Inter Medium | 13 sp |
| `PageNumber` | Inter Medium | 14 sp |
| `TileTitle` | Inter Medium | 13 sp |
| `PanelSub` | Inter Normal | 11 sp (11.5 sp in switch rows) |
| `PanelTitle` | Inter SemiBold | 13.5 sp |
| `BarText` | Inter Medium | 12.5 sp |
| `BarTextStrong` | Inter SemiBold | 12.5 sp |
| Tab name | Inter (aiText 13) Medium; SemiBold when current | 13 sp |

### 0.4 Icons (`ui/Sym.kt`, `SymIcon`)

All icons are Material Symbols glyphs from the bundled font, referenced by name `Sym.Xxx` (codepoint in brackets). `SymIcon(sym, size, tint, filled)`: `filled = false` = outline style (default); `filled = true` used only where stated (active cluster button, current tab, bookmarked page).

Custom-drawn tool icons (`ui/ToolIcons.kt`, `ui/PenUi.kt`, `ui/EditorToolbar.kt`) are described in §8.

---

## 1. Tab strip (`ui/TabStrip.kt`, `EditorWithTabs` / `TabStrip`)

**Shown only when ≥ 2 notebooks are open.**

- Row: height **40 dp**, background **sidebar**, full width. Bottom edge: 1 dp line in **outline** across full width.
- Left padding **6 dp**. Tabs scroll horizontally if they don't fit.
- Tab width = (available − 6 − 40) ÷ tab count, clamped:
  - one name: min **160 dp**, max **232 dp**;
  - "side by side" pair (two names): min **208 dp**, max **304 dp**.
- Each tab (per tab Box):
  - Inner padding: horizontal **2 dp**, vertical **4 dp**; shape **rounded 10 dp**; start padding **10 dp**.
  - Current tab: fill **primarySoft**, no border. Other tabs: transparent fill, 1 dp **outline** border.
  - Lifted (being dragged): shadow **8 dp**, fill **card**.
  - Content row, spacing **6 dp**, vertically centred:
    1. Icon **16 dp**, tint = onPrimarySoft (current) or textMuted. Icon = `Sym.Description` for a page notebook, `Sym.AllInclusive` for a canvas. **Filled when current.**
    2. Title = notebook title, or "Untitled" if blank. Inter 13 sp, Medium (SemiBold when current), colour onPrimarySoft (current) or text. One line, ellipsis.
    3. If a second name is "beside" it: 1 dp × 14 dp divider (tint colour), then the other name (max width = (tab width − 91 dp) ÷ 2).
    4. Close button: **34 dp** wide, full height, `Sym.Close` **16 dp** tint as icon. Content description "Close tab".
- **Click tab** (not current): switches to that notebook. Click on current tab: nothing.
- **Long-press tab** (haptic "LongPress"): opens a menu (`OiMenu`):
  1. "Close" (`Sym.Close`)
  2. "Close the others" (`Sym.LayersClear`)
  3. "Open beside this one" (`Sym.SplitscreenRight`) — hidden for the current tab
  4. "Show in library" (`Sym.FolderOpen`)
- **Drag** (after long-press, move > touch slop): tab follows the finger; others slide to make room (spring stiffness 700). Drop → reorder. Drop without move → opens menu. Dragging to a strip edge (36 dp) auto-scrolls at 9 dp per frame.
- **Add button** (right end): 40 dp circle, `Sym.Add` **21 dp**, tint textMuted. Opens the notebook picker ("Open another notebook").
- Strip scrolls so the current tab stays in view.

---

## 2. Top-left cluster (`SideCluster`)

Not a titled block; it is a **floating dock-style bar** (see §3 for frame). Items in order, each a **40 dp** circle button (`BarButton`), icon **20 dp**:

| # | Label (content description / tooltip) | Icon | Click |
|---|---|---|---|
| 1 | "Back to library" | `Sym.ArrowBack` | Back to library |
| — | divider (1 × 20 dp, outline) | | |
| 2 | "Stylus only: fingers scroll" (when on) / "Fingers draw" (when off) — not in view-only | `Sym.DoNotTouch` (on) / `Sym.TouchApp` (off) | Toggles stylus-only. Button is **on** while stylus-only. |
| 3 | "Pages" — only for page notebooks | `Sym.ThumbnailBar` | Opens the rail / page manager. **on** while open. |
| 4 | "Search this notebook" | `Sym.Search` | Toggles search bar. |
| 5 | "Summarize" | `Sym.AutoAwesome` | AI feature — out of scope. |
| 6 | "Settings" — not in view-only | Settings gear (custom `SettingsGearIcon`, not read) | Opens settings. |
| 7 | "Switch notebook" | `Sym.MenuBook` | Opens notebook picker. |

Button states (`ClusterButton`):
- Normal: icon tint **textMuted** (disabled: textFaint), no fill.
- **On**: fill **primarySoft** circle, 1 dp **primary** ring, icon tint **onPrimarySoft**, icon **filled**.

Compact mode (window < 1100 dp): only Back plus a `Sym.Widgets` "Notebook tools" panel button (40 dp; dot 7 dp primary when stylus-only is on or an update waits). Its panel is 296 dp wide and holds: Stylus-only row, tiles Pages / Search / Summarize / Notes, Settings row.

**Title**: there is **no title element** in the top-left cluster. The notebook title only appears in the tab strip.

---

## 3. Dock frame (`FloatingBar(dock = true)`) and bar line

Used by the tool dock, the top-left cluster and the top-right cluster.

- Shape: **rounded 26 dp** (dock) / 22 dp (settings bar).
- Shadow: **14 dp** (dock) / **10 dp** (settings bar), ambient and spot colour black.
- Fill: **card**; border: 1 dp **outline**.
- Content text colour: text.

Bar line (`BarLine`), horizontal, dock:
- Row padding: start **8 dp**, end **8 dp** (4 dp end when a fixed end slot exists → 2 dp), top **6 dp**, bottom **6 dp**. Vertically centred.
- Item spacing: **2 dp** (dock) / **4 dp** (settings bar).
- Dock height = 40 + 12 = **52 dp**.

Settings bar (non-dock):
- Padding: start/end **8 dp**, top/bottom **5 dp**. Spacing **4 dp**.
- Height is the tallest child + 10 dp. Children are 32 dp (choices, pills, tune button) → **42 dp** computed. (The source comment says "44-dp settings bar"; I computed 42. The developer should confirm against a screenshot.)

Dividers:
- Dock divider: **1 × 20 dp**, horizontal padding 1 dp each side, fill **outline**.
- Settings-bar divider: **1 × 18 dp**, same.

---

## 4. Tool dock (`Toolbar`, top position)

Horizontal row, in this exact order (default: none hidden, order = `ToolId.entries`):

1. **Undo** — `Sym.Undo` (tint textMuted; disabled = textFaint). "Undo". Enabled only when there is something to undo.
2. **Redo** — `Sym.Redo`. "Redo". Same rule.
3. Divider (dock).
4. Tools in user order (all visible by default):

| # | Label | Glyph | Tap | Second quick tap (≤ 400 ms, same button) |
|---|---|---|---|---|
| 1 | Pen | `PenTypeIcon` (§8) | selects pen | opens pen settings bar card |
| 2 | Highlighter | `HighlighterIcon` | selects highlighter | opens highlighter card |
| 3 | Eraser | `EraserIcon` + filter dot | selects eraser | opens eraser card |
| 4 | Lasso select | `LassoIcon` + filter dot | selects lasso | opens lasso card |
| 5 | Shapes | `Sym.Category` 21 dp | selects shapes | opens shapes card |
| 6 | Tape | `TapeGlyph` | selects tape | opens tape card |
| 7 | Text | `Sym.TextFields` 21 dp | selects text | opens text card |
| 8 | Insert image | `Sym.AddPhotoAlternate` 21 dp | opens image popover (Choose from photos / Paste image from clipboard) | — |
| 9 | Laser pointer | `LaserIcon` in laser colour | selects laser | opens laser card |
| 10 | Sticky note | `StickyIcon` in sticky fill | selects sticky | opens sticky card |
| 11 | Ruler | ruler kind icon (not read) | toggles ruler add-on | opens ruler settings |
| 12 | Clipboard | `Sym.ContentPaste` 20 dp | opens clipboard popover | — |
| 13 | Table | `Sym.TableChart` 20 dp | selects table | opens table card |
| 14 | Insert space | `Sym.Expand` 21 dp | selects space tool | — |

Tool button (`ToolButton`):
- Size **40 dp** circle. Selected: fill **primarySoft** (fades in over 140 ms), 1 dp **primary** ring, glyph colour **onPrimarySoft**. Unselected: glyph colour **text**.
- "Peeked" (hover) state: fill **field**.
- Eraser shown lit while the pen is erasing (pen end).

5. Divider (dock).
6. **Show/Hide tool settings** arrow: 40 dp button; inner 32 dp circle. Closed: `Sym.ExpandMore` (chevron down). Open: `Sym.ExpandLess`, inner circle fill **primarySoft**, icon onPrimarySoft. Icon 20 dp, tint textMuted when closed. Descr: "Show tool settings" / "Hide tool settings".

Colour-coded glyph filter dot (eraser, lasso): when the filter is not the default, a **7 dp** dot at the icon's top-right, fill **primary** (or **#F59F00** if the eraser would take tables/pictures/notes), with 1 dp **card** border.

---

## 5. Tool settings bar (under the dock)

Shows the settings of the current tool (or of the hovered tool). Only when open. Each item is a 32 dp (or 30 dp colour) control. Order listed per tool.

### 5.1 Common pieces

- **Colour swatch** (`ColorDot`, bar): touch **30 dp**, dot **18 dp** (60 %). Unselected: dot fill colour; luminance < 0.1 or > 0.9 gets a 1 dp **textFaint** ring. Selected: fill **primarySoft**, 1.5 dp **primary** ring, inner dot 68 % of touch size (≈ 20.4 dp) with 1.5 dp **white** ring.
- **Colour wheel button** (`ColorWheelButton`, rainbow sweep gradient: red, yellow, green, cyan, blue, magenta, red). Touch 30 dp, ring 67 % (≈ 20 dp). Custom colour: fill primarySoft + 1.5 dp primary ring, centre dot in the custom colour with 1 dp white border; else a 40 % centre dot in **card**. Opens colour picker.
- **Pencil** (edit palette): `PaletteButton` **28 dp**, fill **field**, icon `Sym.Edit` 15 dp textMuted. Label "Edit colours".
- **Width dot** (`WidthDot`): touch **32 dp** circle. Dot diameter = `9 × (width ÷ middle preset)^0.8` dp, clamped to **3–20 dp**. Unselected dot: textMuted. Selected: fill primarySoft, 1 dp primary ring, dot onPrimarySoft.
  - Tap an unselected circle: picks it.
  - Tap the selected circle: opens the **width slider popup** (below).
- **Width slider popup** (`WidthSlider`): padding **16 dp** around it; row height **44 dp**, radius **22 dp**, fill card, 1 dp outline border, shadow 10 dp, inner horizontal padding 8 dp, spacing 8 dp:
  1. `Sym.Remove` round button **32 dp** ("Thinner"), disabled at min.
  2. Slider **170 dp** wide (`OiSlider`, quadratic mapping: position = √((w − min) ÷ (max − min)); value = min + range × pos², snapped to step).
  3. `Sym.Add` round button **32 dp** ("Thicker"), disabled at max.
  4. Value pill: height **32 dp**, radius 16 dp, fill **field**, horizontal padding 12 dp, text "`1.35 pt`" (12.5 sp SemiBold). Format: up to 2 decimals, no trailing zeros.
  - − / + step to the next step above/below (from a value between steps, e.g. 1.35 → 1.3 / 1.4).
- **Small round button** (`SmallRoundButton`): 30 dp (32 in the popup) circle, fill **field**, icon 16 dp (textMuted; textFaint when disabled).
- **Tune button** (`ToolSettingsButton`): 32 dp circle; fill **field** (closed) or **primarySoft** (open); icon `Sym.Tune` 18 dp (textMuted / onPrimarySoft). Label "Tool settings". Opens the tool's **card** (§7).
- **Segmented pill** (`BarSegmented`, horizontal): height **32 dp**, radius 16 dp, fill **field**, padding 3 dp, spacing 2 dp. Each segment radius 13 dp, horizontal padding 12 dp, text 12.5 sp. Picked segment: fill primarySoft, text SemiBold onPrimarySoft; other text Medium textMuted.
- **Choice** (`BarChoice`): round **32 dp**. Selected: fill primarySoft + 1 dp primary ring; icon onPrimarySoft. Else icon text.
- **Symbol choice** (`BarSymChoice`): `BarChoice` with icon **18 dp**.
- **Pill** (`BarPill`): height **32 dp**, radius 16 dp, fill **field**. Padding start/end 10/12 dp (icon-only: 7/7 dp). Spacing 6 dp. Icon 16 dp (text colour; textFaint when disabled). Text 12.5 sp Medium.

### 5.2 Pen bar (tool = Pen)

Left to right (each `|` = divider):

1. **Pen pill** (`PenPill`): leading `PenTypeIcon` 19 dp in text colour + type label (e.g. "Ballpoint") + `Sym.ExpandMore` 16 dp. Vertical bar: icon only. Label "Pen: Ballpoint". Tap → pen menu (§6.1).
2. **Line-style pill** — **Ballpoint only**. Leading `LineStyleSample` (24 × 16 dp, 20 dp wide vertical) + label ("Solid", "Dashed", "Long dash", "Dotted"). Tap → menu (200 dp wide; items: 36 dp sample + label `OiType.Label` 14.5 sp; selected row fill primarySoft; row padding 12 dp horizontal, 11 dp vertical; radius 12 dp).
3. |
4. **Colour swatches**: every swatch of the active ink palette (light or dark paper; §6.2), then the wheel button, then the pencil.
5. |
6. **Width dots**: 3 presets (§9).
7. |
8. **Favourite pens** (only if any saved): one 32 dp circle each, 24 × 20 dp mini ink sample inside. Selected: primarySoft fill + primary ring. Tap = switch to that pen. Label "Favourite: <pen>, <width> pt".
9. |
10. **Tune** (end slot, outside the scroll): opens Pen card (§7.1).

### 5.3 Highlighter bar

1. Colour swatches + wheel + pencil (as above).
2. |
3. Width dots (highlighter presets, §9).
4. |
5. Tune → Highlighter card (§7.2). The card has a pinned test sheet.

### 5.4 Eraser bar

1. `BarSegmented`: **"Partial" | "Whole stroke"** (vertical: "Part" | "Whole"). Selected index = Partial when mode is Partial.
2. |
3. Three size choices (`EraserSizeButton`, 32 dp round): ring dots **7 / 14 / 20 dp**, 1.5 dp tint outline (accessibility: "small/medium/large eraser"). Selected: ring style of `BarChoice`.
4. |
5. `BarSymChoice` **Sym.InkPen** — "Ink only" (toggle). Filter = `INK_ONLY`.
6. `BarSymChoice` **Sym.InkHighlighter** — "Highlighter only" (toggle). Filter = `HIGHLIGHTER_ONLY`.
7. |
8. Tune → Eraser card (§7.3).

### 5.5 Lasso bar

1. `BarSegmented`: **"Freehand" | "Rectangle"** (vertical: "Free" | "Rect").
2. |
3. `BarSymChoice` **Sym.TouchApp** — "Select on touch" (toggle).
4. |
5. `BarPill` **"Paste"** with `Sym.ContentPaste` 16 dp (text hidden when vertical). Disabled when clipboard empty.
6. |
7. Tune → Lasso card (§7.4).

### 5.6 Shapes bar

1. Shape choices (32 dp round, icon 20 dp): **Line, Arrow, Rectangle, Ellipse** (the "quick" four). If the current kind came from the card and isn't one of these, it is shown too.
2. |
3. Colour swatches + wheel + pencil.
4. |
5. Width dots (shape presets, §9).
6. |
7. Tune → Shapes card (§7.5).

### 5.7 Laser bar

1. Colour dot (30 dp, shows laser colour, opens its card).
2. |
3. Mode choices (32 dp round): "Laser: Dot", "Laser: Line", "Laser: Delay" (icons: dot; dot with fading trail; line with fade).
4. |
5. Tune → Laser card (§7.6).

### 5.8 Tape, Table, Sticky, Text, Space

Brief only (not specified in detail, per instructions):
- **Tape**: 5 colour dots (#F2C94C, #F08CA0, #92C9F4, #8ED1A6, #303046) + wheel; segmented pattern pill (Solid / Dots / Stripes); Tune card "Tape" (thickness slider 4–72 pt, default 18 pt).
- **Table**: table options (not read); card "Table".
- **Sticky**: sticky options; card "Sticky note".
- **Text**: text options (`TextOptions`, not read) with colour dots limited to the first 3 swatches; card "Text box".
- **Insert space**: hint only: "Drag down to add space, up to close a gap".

---

## 6. Pen type, colour picker, palettes

### 6.1 Pen type picker (`PenPill` menu, width **316 dp**)

Rows in order:

| Pen | Hint (sub-label) | Icon | Key | Width defaults (pt) |
|---|---|---|---|---|
| Ballpoint | "Even lines for every day" | `PenIcon` (§8) | pen | 0.8 / 1.35 / 2.2, default 1.35 |
| Fountain | "Livelier lines, fine ends" | fountain tip | fountain | 1 / 1.6 / 2.6, default 1.6 |
| Calligraphy | "Flat nib, thick and thin" | flat-nib tip | calligraphy | 2.5 / 4 / 7, default 4 |
| Brush | "Hair-thin to very thick" | brush tip | brush | 2.5 / 4.5 / 8, default 4.5 |

- Row: padding 12 dp horizontal, 9 dp vertical; radius 12 dp; selected fill primarySoft. Icon, then text column (label `OiType.Label` 14.5 sp; hint `OiType.Meta` 11.5 sp, line height 14 sp), then a 56 × 30 dp ink sample (max ink 9 dp).
- Below a divider: label "Favourites" (`OiMenuLabel`), then saved pens (max **6**): 44 × 26 dp sample + name ("Fountain, 1.6 pt", 14 sp, one line) + `Sym.Close` remove button 34 dp.
- Last row (one of): "This pen is a favourite" (disabled, `Sym.Star`) / "Remove one to save another" (disabled) / **"Save this pen"** (`Sym.Add`, description "Its colour and width too").

### 6.2 Colour palettes (defaults, `ui/ColorPicker.kt`, `ui/Palettes.kt`)

Palette used depends on paper: light paper → **INK_LIGHT**; dark paper or dark PDF page → **INK_DARK**.

| Palette | Max swatches | Default colours (in order) |
|---|---|---|
| INK_LIGHT (pens, highlighter, shapes, text) | 8 | #1B1B1F black, #3B5BDB blue, #E03131 red, #2F9E44 green, #F59F00 amber, #9C36B5 purple |
| INK_DARK | 8 | #F1F3F5 white, #74C0FC light blue, #FF8787 coral, #69DB7C mint, #FFD43B yellow, #DA77F2 lavender |
| LASER | 8 | #FF1744 red, #FF6D00 orange, #FFD600 yellow, #00E676 green, #00E5FF cyan, #D500F9 purple, #FFFFFF white |
| STICKY | 8 | #E6E6E6 grey, #FFB3A7 coral, #FFD3A8 peach, #FFE08A yellow, #BDEBB8 green, #B5EFE4 mint, #ADD8FF blue, #D9C8FF lavender, #FFBCDC pink |
| TABLE_BORDER | 8 | #1B1B1F, #5C6370, #E03131, #1098AD, #3B5BDB, #2F9E44 |
| TABLE_FILL | 7 (+ "No colour") | #E9ECEF, #FFE3E3, #FFF3BF, #D3F9D8, #D0EBFF, #E5DBFF, #FFFFFF |
| Text background (`TextBackgrounds`, first 5 shown + "No colour" + wheel) | 5 | #FFF3BF, #D0EBFF, #D3F9D8, #FFDEEB, #E9ECEF (#FFFFFF is 6th, not shown in the first-5 row) |

Editor state (`PaletteEdit`): when pencil is pressed, each swatch gets a **×** (13 dp, card fill, 1 dp outline, close icon 9 dp, top-right corner; hidden when only 1 colour is left). Tap a swatch = replace it (opens picker "Replace colour", confirm "Replace"). Then:
- "Add a colour" (`Sym.Add`, primary icon, 1 dp outline ring; hidden at max). Picker title "Add colour", confirm "Add".
- "Back to the default colours" (`Sym.RestartAlt`; disabled when already default).
- "Done editing colours" (`Sym.Check`; fill primarySoft, 1.5 dp primary ring).
Palettes persist per tablet in app settings.

Night mode: swatches show what the ink will look like on the page (`NightMode.ink`).

**Default pen colours** (`ToolMemory.colors`): pen, shapes = **#1B1B1F** (first swatch of INK_LIGHT); highlighter = **#F59F00** (amber, index 4). Highlighter draws with alpha 0x60.

### 6.3 Colour picker dialog (`ColorPickerDialog`)

- Width **360 dp**, radius **24 dp**, shadow 18 dp, card fill, 1 dp outline. Padding start/end 20 dp, top 18 dp, bottom 20 dp. Vertical spacing 16 dp.
- Header row (height 34 dp): badge 32 dp (radius 10 dp, fill primarySoft, `Sym.Palette` 18 dp onPrimarySoft), gap 10 dp, title (InterDisplay SemiBold 17 sp), close button 34 dp circle (fill field, `Sym.Close` 18 dp textMuted).
- Default title **"Pick a colour"**; confirm button **"Use colour"**. Others: "Laser colour", "Text background", "Replace colour"/"Add colour".
- **Hue/saturation wheel**: 220 × 220 dp. Hue around the circle (sweep: red, yellow, green, cyan, blue, magenta, red); saturation from centre (white) to rim; a black overlay for brightness. Thumb: 11 dp dot in picked colour, 9.5 dp white ring 3 dp, 12.5 dp dark ring alpha 0.35. Picking on a black wheel raises brightness to 100 %.
- Row: label "Brightness" + value pill (e.g. "100%").
- **Brightness bar**: height **24 dp**, track 16 dp tall, radius 8 dp, gradient black → full colour, 1 dp outline; thumb 11 dp circle with 1.5 dp white ring.
- Row: **old | new** swatches (each 50 × 40 dp, joined in one box radius 12 dp, 1 dp outline) then **HEX** field: height 40 dp, radius 12 dp, fill field, horizontal padding 14 dp; "HEX" label 12 sp Medium textMuted; input width 110 dp, 14 sp SemiBold, right-aligned, uppercase, `#` prefix, 6 hex digits, max 6 chars. Typing 6 digits updates the wheel.
- Buttons row (right-aligned, spacing 10 dp): **Cancel** (fill field, text text) and confirm (fill primary, text onPrimary). Pill: height **42 dp**, radius 21 dp, horizontal padding 20 dp, 14 sp SemiBold.

---

## 7. Settings cards (`ToolSettingsPopup`, `ui/ToolCards.kt`, `ui/ToolSettingsCard.kt`)

### 7.0 Card frame

- Width **360 dp**; radius **24 dp**; shadow **18 dp**; fill **card**; 1 dp **outline** border.
- Padding: start/end **20 dp**, top **18 dp**, bottom **20 dp** (0 when pinned). Column spacing **14 dp**. Max height = window − 24 dp − 48 dp shadow room.
- Header row (height 34 dp): badge 32 dp (radius 10 dp, primarySoft, icon 18 dp onPrimarySoft), gap 10 dp, title (InterDisplay SemiBold 17 sp), close button 34 dp circle (field, `Sym.Close` 18 dp textMuted, "Close").
- **Placement**: just below the anchor button (or above it if the button is in the bottom half of the window), 12 dp gap, left edge aligned with the button; clamped to a 12 dp window margin. Transparent 24 dp shadow room around it.
- **Dismiss**: tap outside, Back, or the × button. Pinned card (pen, highlighter, laser): the test sheet stays at top; the rest scrolls. A resting palm is ignored while the stylus is on or near the card (500 ms / 200 ms guard).
- **Test sheet** (pinned): height **168 dp**, radius **16 dp**, 1 dp outline border, paper fill white (light) / **#16171B** (dark). Shows a sample until the user writes; "Clear" chip (bottom-right, 13 sp Medium) after writing.

Common card pieces:
- **Preview well**: height **108 dp** (radius 16 dp, fill bg, 1 dp outline).
- **Card label** `CardLabelStyle` 13.5 sp SemiBold text colour.
- **Card hint** 12 sp Normal textMuted.
- **Card divider**: 1 dp outline, full width.
- **Value pill** (end of a label row): height 26 dp, radius 13 dp, fill field, horizontal padding 10 dp, text SemiBold 12 sp.
- **Step slider** (`StepSlider`): row with **−** (32 dp round, "Less"/"Thinner" label) | slider (flexible) | **+** (32 dp round). Spacing 8 dp.
- **Slider** (`OiSlider`): height **28 dp**. Track **4 dp** tall, full width, fill **field**; filled part **primary**; round ends. Thumb: **16 dp** diameter (radius 8 dp) in primary, with a 2 dp **card** halo. Optional steps snap.
- **Preset row** (`PresetRow`): three tiles, height **32 dp**, radius 12 dp, spacing 8 dp, equal width. Selected: fill primarySoft, 1 dp primary border, SemiBold text onPrimarySoft; else fill field, Medium textMuted. Text 12 sp.
- **Card tile** (`CardTile`): height default **56 dp**, radius 14 dp. Selected: fill primarySoft + 1.5 dp primary border; else fill field.
- **Title tile** (`TitleTile`): card tile + title (13 sp SemiBold) + 2 dp gap + subtitle (11 sp).
- **Icon tile** (`IconTile`): height **54 dp**, radius **12 dp**, icon box 22 dp, gap 5 dp, label 12 sp.
- **Switch** (`OiSwitch`): **44 × 26 dp**, radius 13 dp, padding 3 dp, knob **20 dp**. On: fill primary, knob onPrimary, knob right. Off: fill card with 1 dp outline border, knob textMuted, knob left.
- **Switch row** (`SwitchRow`): title (13.5 sp Medium; SemiBold when strong) + optional 2 dp gap + subtitle (11.5 sp) + switch; text column takes remaining width, 12 dp end padding.
- **Icon segmented** (`IconSegmented`): height 38 dp, radius 12 dp, fill field, padding 3 dp, spacing 2 dp; each cell 34 dp wide, radius 9 dp, icon 18 dp; picked fill primarySoft.
- **Text segmented**: height 36 dp, radius 18 dp, fill field, padding 3 dp; segment radius 15 dp, horizontal padding 12 dp.
- **Card buttons** (`CardButton`): full width. Primary: height **44 dp**, radius 22 dp, fill primary, text onPrimary. Secondary: height 40 dp, radius 14 dp, fill field, text text. Danger: height 40 dp, radius 14 dp, fill field, text danger. Link: transparent, text primary. Text 13 sp SemiBold; optional icon 18 dp + 8 dp gap.
- **Colour row** (`CardColours`): spread across the card (space-between). Swatches **28 dp** touch, dot **24 dp**; wheel button 28/24 dp; pencil button 28 dp (in-card editing as in §6.2).

### 7.1 Pen card

Title **"Ballpoint"** (or the pen's label), icon `Sym.InkPen`. Pinned test sheet (pen ink, sample is a looping stroke at page zoom, hint "Write here to try your pen").

In order:
1. **Thickness** label row (value pill "1.35 pt"), step slider (Thinner / Thicker), preset row (3 presets, §9).
2. Divider.
3. **Nib angle** — **Calligraphy only**. Label row value "45°" (default 45, range 0–175 in 5° steps; 36 positions). Step slider (Flatter / Steeper). Hint: "Lines along the nib are thin, lines across it thick. Right-handed writers often use about 45°, left-handed ones about 135°."
4. Divider (calligraphy only).
5. **Pressure**: label row value ("Off" at 0, else 0–10; default 5, calligraphy 0). Step slider 0–10 (Less pressure effect / More pressure effect). Hint: "How much pressing harder thickens the line." (calligraphy: "A real flat nib hardly reacts.")
6. Divider.
7. **Line style** — **Ballpoint only**: label "Line style"; four card tiles (height 34 dp, radius 10 dp) each with a 34 dp `LineStyleSample`: Solid, Dashed, Long dash, Dotted.
8. **Steady lines** label: "Steady lines · off" (0) or "Steady lines · N" (1–10). Step slider 0–10 (Less steady / Steadier). Hint: "Evens out small shakes. The ink trails a little behind the pen." Default **0**.
9. **Scribble to erase** switch. Subtitle "Scratch back and forth over ink to erase". Default **off**.
10. **Hold to draw shapes** switch. Subtitle "Keep the pen still at the end of a line, circle, box, triangle, hexagon or arrow". Default **on**.
11. Label "Colour" + colour row (palette per paper, wheel, pencil).

### 7.2 Highlighter card

Title "Highlighter", icon `Sym.Draw`. Pinned test sheet (printed words "Key theorem & proof / and a worked example" in 12 pt scaled, drawn under the ink; hint "Highlight here to try it").

1. Thickness (presets 7 / 11 / 16 pt; default 11).
2. Divider.
3. **Straight lines** switch — "Always draw a straight line, level or upright when nearly so". Default **off**.
4. **Hold to straighten** switch — "Keep the pen still at the end of a line" — shown only when Straight lines is off. Default **on**.
5. Hint: "Highlighter always goes under pen ink and printed text."
6. Label "Colour" + colour row.

### 7.3 Eraser card

Title "Eraser", icon `Sym.InkEraser`. No test sheet.

1. Preview well (108 dp) with a blue ring (**#3B5BDB** at 19 % alpha fill, 2 dp border) sized **SMALL 22 dp / MEDIUM 38 dp / LARGE 58 dp**.
2. Two title tiles (equal width, spacing 10 dp): **"Partial"** "Rub out parts" | **"Whole stroke"** "Remove whole line". Default: Partial.
3. Label "Size", then three icon tiles (equal width, spacing 8 dp): **Small / Medium / Large** with rings 9 / 15 / 21 dp. Default: Medium.
4. Divider.
5. **"What it erases"** `TargetFilterBlock`:
   - Title row: label, text links **"All"** (primary; disabled when already all) and **"Reset"** (when default isn't all; disabled when at default).
   - Preset chips (2 per row, height 34 dp, radius 12 dp, fill field, selected primarySoft + primary border): **"Ink only"**, **"Highlighter only"** (toggle; tapping the active one resets to default).
   - Spacer 2 dp, then 9 type chips, 3 per row: **Handwriting, Highlighter, Shapes, Typed text, Pictures, Tape, Link badges, Tables, Sticky notes**. Each toggles.
   - If nothing is on: hint "Nothing is switched on, so this tool does nothing."
   - Default filter = all types **except** Tables, Pictures, Sticky notes.
6. Hint (varies): if Tables / Pictures / Sticky notes are on → "Pictures, tables and sticky notes that are switched on go whole as soon as the eraser touches them. You can undo this."; if filter = Ink only → "Only pen and highlighter ink goes. Switch Ink only off to erase shapes, typed text, tape and link badges too."; else → "Pictures, tables and sticky notes stay unless you switch them on here."
7. Divider.
8. **Grow when moving fast** switch. Subtitle (partial): "Rub fast to clear more, slow down for details. May lag on older tablets."; (whole): "Only works with Partial. Whole stroke keeps the size above." Default **off**.
9. **Back to pen after erasing** switch — "Switch back when stylus lifts". Default **on**.
10. Divider.
11. Danger card button: "**Clear current page**" (paged) or "**Clear canvas**" (canvas), `Sym.Delete`. Opens confirm dialog (title = the label + "?", message "All ink and objects on it will be removed. You can undo this.", confirm "Clear").

Eraser radii (`EraserSize.radiusDp`, screen size, not zoom-dependent): **SMALL 5 dp, MEDIUM 11 dp, LARGE 22 dp**.

### 7.4 Lasso card

Title "Lasso select", icon `Sym.LassoSelect`. No test sheet.

1. Preview well (108 dp) showing a dashed blue shape (freehand = oval, rectangle = rect; 160 × 44 dp, dash 6/4 dp, stroke 1.5 dp, fill alpha 0.18) and a wavy 2.5 dp stroke in text colour.
2. Two title tiles: **"Freehand"** "Draw any loop" | **"Rectangle"** "Drag a box". Default Freehand.
3. Switch **"Select on touch"** — "Picks up everything the loop touches, even a little". Default **off**.
4. **"What it picks up"** `TargetFilterBlock` (default = all): links "All"/"Reset"; presets (2 per row): **"Handwriting only", "Highlighter only", "Text only", "Pictures only"** (label gets " only" because default is all); then 9 type chips as in §7.3. Default = all types.
5. Card button (secondary): **"Paste at centre"** (`Sym.ContentPaste`), disabled when clipboard empty.
6. Card button (link): **"Open clipboard history"** (switches card to clipboard list).
7. Hint: "Tip: long-press empty paper to paste at a spot, or long-press a picture or sticky note to select it."

### 7.5 Shapes card

Title = shape kind label (default "Line"), icon `Sym.Category`.

1. Preview well (108 dp) with the shape drawn at 104 × 64 dp in the ink colour (made visible on the background).
2. Label = kind label (e.g. "Line", "Arrow", "Rectangle", "Ellipse", …).
3. **Grid of 34 shape tiles**, 6 per row, spacing 6 dp, each tile height **44 dp**, radius **12 dp**, icon 24 dp (selected: primarySoft + 1.5 dp primary border; text onPrimarySoft):
   Ellipse, Triangle, Rectangle, Diamond, Parallelogram, Trapezoid, Line, Arrow, Block arrow, Curve, Connected lines, Polygon, Hexagon, Pie, Star, Sphere, Cone, Cylinder, Cuboid, Pyramid, Prism, Hemispheres, Sine, Cosine, Axes (2D), Axes (3D), Parabola, Cubic, Brace, Arc, Heart, Speech box, Speech bubble, Thought.
   - Sine / Cosine / Parabola / Cubic icons are the formula text (sin, cos, x², x³) at 62 % of icon size.
   - Arrow icon = `Sym.ArrowRightAlt`.
4. Hint (point-type kinds only): "Drag to draw the first line, then tap where each next point goes. Tap the last point again to finish."
5. **Stroke width**: label row + step slider + **no preset row** (WidthBlock with showPresets = false). Default 2 pt.
6. **Line type**: four tiles (Solid, Dashed, Long dash, Dotted), as in §7.1. Default Solid.
7. Label "Colour" + colour row.

Default shape kind: **Line**.

### 7.6 Laser card

Title "Laser pointer", icon `Sym.Flare`. Pinned laser test sheet (`LaserDemo` loops a figure-eight for dot/line, or a draw-wait-fade wave for delay; hint "Point here to try it").

1. Three icon tiles: **Dot / Line / Delay** (height 54 dp).
2. Label row **"Size"** with value 1–5 (default **3**). Slider, 5 positions (steps 3). Radii: **2.5 / 3.5 / 4.5 / 6 / 8 dp** for sizes 1–5.
3. Mode-specific:
   - Dot: nothing.
   - Line: label **"Trail length"**, value "0.5 s" (default **0.5 s**); slider 0.2–2.0 s, 0.1 s steps (steps 17).
   - Delay: label **"Fade-out delay"**, value "1.5 s" (default **1.5 s**); slider 0.5–5.0 s (steps 8, 0.5 s steps).
4. Label "Colour" + LASER palette row (default first is **#FF1744**). Picker title "Laser colour".

Laser defaults: mode **Dot**, size **3**, colour **#FF1744**, trail **0.5 s**, fade delay **1.5 s**.

### 7.7 Other cards (brief)

- **Tape**: thickness slider 4–72 pt, default 18 pt; body text "Drag to cover. Tap or hover to fade and reveal the answer. Exports keep the cover but still contain the answer."
- **Table**, **Sticky note**, **Text box**: not detailed here (see source `TableUi.kt`, `StickyNotes.kt`, `TextEditing.kt`).
- **Clipboard** (from Lasso card or clipboard button): hint when empty: "Nothing copied yet. Select something with the lasso and tap Copy: it shows up here, in every notebook." Otherwise "Tap to paste at centre" + "Clear all" (danger link) and two-column tiles.
- **Insert image** popover: preview well 132 dp with `Sym.AddPhotoAlternate` 30 dp primary and hint; buttons "Choose from photos" (primary, `Sym.PhotoLibrary`) and "Paste image from clipboard" (secondary, `Sym.ContentPaste`).

---

## 8. Custom-drawn tool icons (`ui/ToolIcons.kt`, `ui/PenUi.kt`)

All on a **24 × 24 grid** scaled to the icon size (scale = min dimension ÷ 24; default icon 23 dp → ≈ 0.958). Stroke **1.5 grid units**, round caps and joins, colour = outline (text colour; onPrimarySoft when selected). Fill colour = ink colour unless stated.

**Pen (ballpoint)** `PenIcon`: group rotated **−45°** around (12, 12).
- Nib (filled ink + outline): triangle (2.5, 12) → (7, 10.2) → (7, 13.8).
- Grip: rounded rect at (7, 10.2), 3 × 3.6, stroke.
- Barrel: rounded rect at (10, 9.8), 11 × 4.4, radius 1.6, stroke.
- Clip: line (14, 9.8) → (19.5, 9.8), width 1.5.

**Pen (fountain / calligraphy / brush)** `PenTypeIcon`: same rotation (−45° about 12, 12).
- Fountain tip (filled): from (1.8, 12), curve control (4.5, 11.2), (6, 9.6) to (9, 9); line to (9, 15); curve (6, 14.4), (4.5, 12.8) back to (1.8, 12). Slit: line (3.5, 12) → (6.4, 12), width 1.1.
- Calligraphy tip (filled): polygon (2.8, 8) → (9, 10) → (9, 14) → (2.8, 16).
- Brush tip (filled): from (1.5, 13), curve (3, 9.5), (5.5, 8) to (9, 9.6); line to (9, 14.4); curve (6, 16), (4, 14.6) back to (1.5, 13).
- Barrel (both): rounded rect (9, 9.8), 12 × 4.4, radius 1.6. Collar: line (12.5, 9.8) → (12.5, 14.2), width 1.5.

**Highlighter** `HighlighterIcon`: rotated −45° about (12, 12).
- Chisel tip (filled ink): (2, 9.5) → (6.5, 8) → (6.5, 16) → (2, 14).
- Body: rounded rect (6.5, 7), 14.5 × 10, radius 2, stroke.
- Colour stripe: rect (13, 7.75), 4 × 8.5, fill ink at **45 %** alpha.

**Eraser** `EraserIcon`:
- Rotated −45° about (12, 10.5): rubber end rect (3.5, 7), 6.5 × 7, radius 1.5, filled **#F08CA0**; full block outline rect (3.5, 7), 17 × 7, radius 1.5; divider line x = 10 from y 7 to 14.
- Un-rotated: rubbed-out line (4, 21) → (9, 21) in outline colour; second segment (11.5, 21) → (14, 21) at **35 %** alpha.

**Lasso** `LassoIcon`:
- Dashed oval (3, 3), 18 × 12.5, dash 2.6 / 2.2.
- Tail: cubic from (8.5, 14.8), controls (7, 17) and (9.5, 18.5), to (7.5, 21.5), stroke.
- Dot: radius 1.3 at (8.5, 14.8).

**Laser** `LaserIcon`:
- Halo: circle r 3.6 at (4.5, 19.5), laser colour at 30 %; dot r 2 at same point, laser colour.
- Rotated −45° about (12, 12): body rounded rect (9.5, 10.2), 12 × 3.6, radius 1.8, stroke; button line (14.5, 10.2) → (16.5, 10.2), width 2.2; beam (5, 12) → (8, 12), width 1.3, laser colour at 70 %.

**Sticky** `StickyIcon`: note polygon (4, 4), (20, 4), (20, 14.5), (14.5, 20), (4, 20), filled with sticky colour at 85 %, outline stroke; fold line (14.5, 20) → (14.5, 14.5) → (20, 14.5).

**Ruler (straight edge)**, **shapes glyphs** (line, rectangle, ellipse) in §5.6/7.5: Line = (0.2s, 0.25s) → (0.8s, 0.75s) stroke 1.6 dp; Rectangle = rounded rect (0.14s, 0.2s), 0.72s × 0.6s, radius 1.5 dp; Ellipse = circle r 0.34s (s = icon size).

**Tape glyph** `TapeGlyph` (23 dp): zig-zag strip with tabs, fill = tape colour at night-adjusted fill, outline 1.3 dp; three small crosses at x = 0.26 / 0.50 / 0.74 of width, each ±0.065 w.

**Other Material glyphs** (name → use): Shapes `Category`; Text `TextFields`; Table `TableChart`; Clipboard `ContentPaste`; Space `Expand`; Image `AddPhotoAlternate`.

---

## 9. Default widths (`canvas/Brushes.kt` `WidthKind`)

| Kind (tool) | Min – max (pt) | Step | Presets (pt) | Default selected | Shown as |
|---|---|---|---|---|---|
| PEN (ballpoint) | 0.1 – 20 | 0.1 | 0.8, 1.35, 2.2 | 2nd = **1.35** | circles + card presets |
| FOUNTAIN | 0.2 – 20 | 0.1 | 1, 1.6, 2.6 | 2nd = **1.6** | same |
| CALLIGRAPHY | 0.5 – 40 | 0.1 | 2.5, 4, 7 | 2nd = **4** | same |
| BRUSH | 0.5 – 40 | 0.1 | 2.5, 4.5, 8 | 2nd = **4.5** | same |
| HIGHLIGHTER | 2 – 60 | 1 | 7, 11, 16 | 2nd = **11** | same |
| SHAPE | 0.1 – 20 | 0.1 | 1.2, 2, 3.3 | 2nd = **2** | circles only (card hides presets) |

- Each tool keeps its own three presets, and the chosen one. A width taken from a saved favourite pen sits outside the circles as a "custom" width.
- Width dot sizing: §5.1.
- Pen/highlighter/shape colours are remembered per kind.

---

## 10. Eraser modes and sizes (summary)

- Modes: **Partial** (default, rubs out part of a stroke), **Whole stroke** (removes whole stroke). Enum: `EraserMode.PARTIAL`, `STROKE`.
- Sizes: **Small 5 dp / Medium 11 dp (default) / Large 22 dp** radius (screen size, zoom-independent).
- Switches: grow when moving fast (off), back to pen after erasing (on).
- What it erases (default): all kinds except tables, pictures, sticky notes. Presets: Ink only, Highlighter only.

---

## 11. Page/zoom chip (`ui/ViewportChip.kt`)

- Container: height **38 dp**, radius **19 dp** (pill), fill **card**, 1 dp **outline** border, shadow **10 dp** (black). Row, centred vertically.
- **Page part** (pages only): text **"3 / 12"** (current / count), ChipStrong 13 sp SemiBold, text colour. Padding start 14 dp, end 6 dp. Tap → **Go to page** menu (width **298 dp**):
  - Label "Go to page".
  - Grid of **42 dp** page tiles, **6 per row**, spacing 6 dp, radius 10 dp, numbered 1…N (text 14 sp Medium). Current: fill primarySoft, 1 dp primary border. Tap = go to page and close.
- **Bookmark** button: **38 dp** circle, `Sym.Bookmark` **20 dp**. Bookmarked: red **#E03131**, filled. Else textMuted outline. Descr "Bookmark this page" / "Remove bookmark".
- Divider: 1 × 18 dp, outline, 2 dp start padding.
- **Zoom part**: text **"100%"** (zoom as % of the fit-to-width scale), ChipText 13 sp Medium textMuted for pages (start 10 dp, end 14 dp; 10 dp when locked). For canvas: SemiBold text, start/end 14 dp, colour text. Tap → **zoom** menu (width **228 dp**):
  - Row: label "Zoom" + right-aligned hint "25%–600%" (11 sp, faint).
  - Preset rows: **50%, 75%, 100%, 150%, 200%, 400%** (selected = current zoom).
  - Divider.
  - **Zoom to fit page** (`Sym.FitScreen`; pages only).
  - **Zoom to fit content** (`Sym.CropFree`).
  - **Lock zoom** (`Sym.Lock`) / **Unlock zoom** (`Sym.LockOpen`).
- **Lock pill** (when locked): 28 dp circle, fill primarySoft, 1 dp primary border, `Sym.Lock` 16 dp onPrimarySoft; tap unlocks. Descr "Zoom locked: tap to unlock". Sits 5 dp from the right.
- Position (landscape / TOP): **bottom-left**, 12 dp inset. Visible for **5 s** after each scroll (`CHIP_VISIBLE_MS = 5000`), stays while a menu is open.
- Zoom range: pinch/clamp = **0.35 × to 6 × fit scale** for paged notebooks (base class `minZoom 0.35`, `maxZoom 6`). The menu's "25%–600%" text does **not** match this clamp (35 %–600 %). Flag for the developer.

---

## 12. Top-right cluster (`RightCluster`)

Same dock frame (§3). Items in order (non-compact):

1. [Focus timer, recording — out of scope]
2. **Night mode**: `Sym.DarkMode` 20 dp, 40 dp circle. Descr "Night mode" / "Night mode is on: tap to turn it off". **On**: primarySoft fill + primary ring.
3. **View only**: `Sym.Visibility` 20 dp. Descr "View only" / "View only is on: tap to edit". **On** style as above.
4. Divider (dock).
5. **More options** (`Sym.MoreHoriz`, descr "More options"): 40 dp. Open → primarySoft + ring. Dot (7 dp primary, offset 27/6 dp, 1.5 dp card border) shows when something inside is on (side-by-side, notes hidden, a tasks/related/marks panel open, or night/view-only when the buttons are in the panel).

**More** panel (`ClusterPanel`, width **264 dp** right-aligned under the button, 8 dp gap; card radius **24 dp**, shadow 18 dp, padding **14 dp**, spacing **10 dp**). Rows:

| Row | Icon | Title / subtitle | Type |
|---|---|---|---|
| Side by side | `Sym.SplitscreenRight` | "Notes or a notebook" | switch |
| Hide my notes (PDF only) | `Sym.Layers` | "Show only the PDF" | switch |
| — divider — | | | |
| Highlights & notes | `Sym.InkHighlighter` | "With bookmarks, in one list" | chevron |
| Tasks | `Sym.Checklist` | "To-dos of this notebook" | chevron |
| Related notes | `Sym.Hub` | "Links & shared terms" | chevron |
| Export | `Sym.IosShare` | "PDF or pictures" | chevron (not in view-only) |
| Original PDF (if attached) | `Sym.PictureAsPdf` | file name | chevron |
| — divider — | | | |
| Page block (not view-only) | caps label "PAGE 3 OF 12" (`OiType.Caps`, faint) | | |
| Page template | `Sym.Palette` | "Size, paper colour, lines" (canvas: "Paper colour, lines") | chevron |
| Save page as template | `Sym.NoteAdd` | "Reuse it for other pages" | — |
| Fold all sticky notes (if any open) | `Sym.StickyNote2` | "Into small markers" | — |
| Open all sticky notes (if any folded) | `Sym.StickyNote2` | "1 is folded" / "N are folded" | — |
| Clear page / Clear canvas | `Sym.InkEraser` (text) | side-by-side small action, 44 dp tall, radius 14 dp, fill field | confirm |
| Delete page (paged, > 1 page) | `Sym.Delete` (danger) | same small action | confirm |
| — divider — | | | |
| Find a feature | `Sym.TravelExplore` | "What Openink can do" | chevron |

PanelRow: height **54 dp**, radius **14 dp**, fill **field**, horizontal padding 12 dp, spacing 10 dp. Icon 20 dp (textMuted), title 13 sp Medium, subtitle 11 sp (one line, ellipsis), optional dot 7 dp primary, chevron `Sym.ChevronRight` 18 dp textFaint. Switch row: height 56 dp, same radius/fill, `OiSwitch`.

Compact mode (window < 1100 dp): only the ⋯ button is shown in the bar (plus Record/Focus while running); the panel carries Focus, Audio, Night, View only.

**Undo and Redo are NOT in the right cluster.** They are the first two items in the dock.

---

## 13. Things not specified or not determinable

- **Title**: no title in the top-left cluster (only in tab strip).
- **Settings-bar height**: comment says 44 dp, computed 42 dp (32 + 2 × 5). Confirm visually.
- **Zoom range**: label says 25–600 %, clamp is 35–600 % (0.35 × fit to 6 ×). Not reconciled in code.
- **Page shadow**: no shadow on pages found in `PagePainter`/`PagedCanvasView` (only a pull-to-fill shadow). Page gap = **28 pt** (`Paper.GAP`). Page size **595 × 842 pt (A4)**; 100 % = page width fills screen width. Note: 100 % zoom = A4 width fills the **screen width**, so a landscape window gives the page's width as the window width.
- **Settings gear icon** (`SettingsGearIcon`), **focus timer**, **recording**, **AI summary**, **split view**: not read (out of scope). **Ruler icon** (`RulerKindIcon`), **Text options** (`TextOptions`), **Table** and **Sticky** card contents, **Tape** colours beyond the list in §5.8: not read in detail.
- **Text colour default**: `ToolMemory.textColor = null` (uses the ink/palette default); exact resolved colour not determined.
- **Sticky default fill**: `StickyStyle()` defaults not read.
- **Table style defaults**: `TableStyle()` not read.
- **Favourite pens**: stored per user, default empty.
- **Eraser mode default when tab first opened**: Partial, Medium (from `ToolMemory`).
- **Hover-to-peek** (`hoverTools` setting, default off): not specified.
- Only the **top** toolbar position is covered. BOTTOM, LEFT, RIGHT are not.
