# Openink library screen — landscape spec (for the Rust/egui port)

Sources (read-only): `ui/LibraryScreen.kt`, `ui/LibraryParts.kt`, `ui/LibraryDialogs.kt`, `ui/OiComponents.kt`. `ui/DialogParts.kt` is NOT used by any library screen or dialog (grep confirmed), so it is not specified. Token and type values come from `ui/Theme.kt`; the switch from `ui/WritingSettings.kt`; the sort/theme enums from `settings/AppSettings.kt`.

Skipped as asked: tasks page and task rows, focus timer and its buttons, graph page, sync details (the sidebar card is kept as a layout slot only), AI/handwriting search (FeatureStrip), multi-select mode and its bar, portrait layout.

## 0. Conventions

- Units: dp for geometry, sp for text. Treat 1 dp = 1 logical px at scale 1.0.
- **Landscape = "wide" = window width ≥ 1000 dp.** Sidebar shown iff wide AND not collapsed; otherwise the 88 dp rail is shown (also when wide and collapsed).
- Shadows: `shadow(E)` = blur E dp, no offset, colour black at default alpha unless stated.
- Hover tooltips (`hoverName`, in HoverNames.kt, not read): icon buttons carry a description label, use it as tooltip.
- Status-bar inset = 0 on Windows (ignore `statusBarsPadding`).
- Colours: `Oi.colors.X` token. Theme follows ThemeMode (System / Light / Dark). Default is Dark unless the system is light. Values in §1.

## 1. Colour tokens (Theme.kt)

| Token | Dark | Light |
|---|---|---|
| bg | #101114 | #F3F4F8 |
| sidebar | #16171B | #FFFFFF |
| card | #1C1D22 | #FFFFFF |
| field | #24252C | #E9EBF1 |
| desk | #26272E | #E7E9F0 |
| outline | #2D2F37 | #DCDFE7 |
| text | #EDEEF3 | #14151A |
| textMuted | #9C9FAD | #5C606E |
| textFaint | #6C6F7C | #8B8F9C |
| primary | #8FA3FF | #3B5BDB |
| onPrimary | #0D1850 | #FFFFFF |
| primarySoft | #262F5E | #E1E6FF |
| onPrimarySoft | #D9DFFF | #1D2E85 |
| danger | #FF8A80 | #C62828 |
| scrim | #A0000000 | #5514151A (unused in library) |

Pure-black option (Settings): bg #000000, sidebar #000000, card #0B0B0D, field #1A1B1F, desk #17181C, outline #2A2C33, primarySoft #1D2550 (others as Dark).

Fixed accents (not themed): `OiAccent.Star` #FFC53D; `OiAccent.DeleteRed` #E5484D; `OiAccent.SyncGreen` #3DD68C.

## 2. Text styles (OiType)

Inter = Inter variable, optical size 14. Inter Display = optical size 32. Sizes are sp.

| Style | Family | Weight | Size | Notes |
|---|---|---|---|---|
| ScreenTitle | Display | Bold | 30 | letter-spacing −0.01 em |
| DialogTitle | Display | SemiBold | 22 | |
| Section | Display | SemiBold | 18 | |
| Brand | Display | Bold | 21 | letter-spacing −0.01 em |
| Label | Inter | Medium | 15 | |
| LabelStrong | Inter | SemiBold | 15 | |
| Body | Inter | Regular | 14.5 | |
| Button | Inter | SemiBold | 14.5 | |
| CardTitle | Inter | SemiBold | 14.5 | |
| Meta | Inter | Regular | 12.5 | |
| Count | Inter | Medium | 13 | |
| Caps | Inter | SemiBold | 12 | letter-spacing 0.08 em; callers pass UPPERCASE text |

Derived sizes used: Count×1.04 = 13.5; Count×1.07 = 13.9; Count×1.08 = 14.0; Count×1.1 = 14.3 (Section×1.1 = 19.8); Label×1.07 = 16.05 (text field); Body×1 unless stated; Caps×0.92 = 11.0 (badges); Meta×0.88 = 11.0 (small badge); LabelStrong×1.03 = 15.5 (folder name); Section×1.05 = 18.9 (empty-state title); Caps at 12 (menu "Update" pill).

## 3. Icons

- `SymIcon(sym, size=22, tint=textMuted, filled=false)`: Material Symbols Rounded glyph, centred, line-height trimmed. `filled=true` uses FILL 1, otherwise FILL 0. Icon names are `Sym.Xxx`; codepoints are in `ui/Sym.kt` (not copied here).
- Per usage, filled/outline is given in the tables below.

## 4. Shared components (OiComponents.kt)

**OiIconButton** — circle, `size` (default 46), background `field` (or transparent), glyph `iconSize` (default 22) in `tint` (default textMuted). Disabled: tint at 40 % alpha. Click = `onClick`.

**OiPill** — row, height 46, radius = height/2, background `field`, default padding start 14 end 16, child gap 8, content centred vertically.

**OiButton** (text pill, height 46, radius 23, label OiType.Button, single line):

| Kind | Background | Text | Padding (start/end) |
|---|---|---|---|
| Primary | primary | onPrimary | 22 / 22 (16 / 22 with icon) |
| Secondary | field | text | same |
| Text | transparent | primary | same |
| Danger | #E5484D | #FFFFFF | same |

Icon (optional) = SymIcon 20 in the text colour, gap 8. Disabled: background `field` (Text kind stays transparent), text textFaint.

**OiSegmented** (grid/list toggle) — height 46, radius 23, background field, padding 4, gap 2, vertical centre. Two options of 38×38 circles. Selected: background primarySoft, icon onPrimarySoft filled. Unselected: transparent, icon textMuted outline. Click selects.

**OiSearchField** — height 46 (48 on narrow), radius height/2, background field, padding start 14 end 10. Focused: 2 dp primary ring. Left: Search icon 22 (primary when focused or has text, else textMuted); gap 10; text field (Label 15, text colour text, single line, IME action Search). Placeholder: Body 14.5 textFaint, one line, ellipsis. When text is non-empty: clear button OiIconButton(Cancel, "Clear search", size 32, iconSize 22, transparent, textFaint, filled). Click on field focuses it.

**OiTextField** — height 52, fill width, radius 14, background field, border 2 dp (primary when focused, transparent otherwise; `danger` when error, unused here). Padding start 14 end 8. Optional leading slot then gap 12. Text Label×1.07 in text colour. Empty placeholder Label textFaint. When text is non-empty: clear button OiIconButton(Cancel, "Clear", size 34, transparent, textFaint, filled). Done key calls onDone.

**OiDialog** — the visible card: width (default 460), radius 26, background card, border 1 dp outline, shadow 24, padding 24 inside. Children stacked with gap 18. Outside the card there is a 24 dp transparent margin. Dismiss on outside tap / back.

**OiDialogTitle** — title in DialogTitle, optional subtitle Body textMuted (one line, ellipsis); gap 4 between.

**OiDialogActions** — row, fill width, top padding 4, gap 8; optional `start` item at the left, weight-1 spacer, then buttons right-aligned.

**OiMenu** (popup) — card background, radius 20, border 1 dp outline, shadow 16, no tonal elevation. Offset default (0, 6). Content width default 260 (menus in this screen use 240, 260, 284 content / 300 total). Content padding horizontal 8.

**OiMenuItem** — fill width, radius 12, background primarySoft when selected else transparent, padding horizontal 12, vertical 11 (10 when icon tile). Optional icon (22 default in tile, 20 otherwise), gap 12. Label: OiType.Button when selected or has description, else Label at 14.5 (Medium). Description (optional): Meta textMuted, one line below label. Colours: text; danger = `danger` token; selected = onPrimarySoft; disabled = textFaint. Icon colour: textMuted, or fg when danger/selected. Selected shows Check 20 at the end.
- Icon tile variant: 40×40 tile radius 12 with `iconBox` colour; icon `iconTint`.

**OiMenuDivider** — full-width 1 dp line in outline, vertical margin 3.

**OiMenuLabel** — Caps, textFaint, uppercase, padding start 12 top 6 bottom 4.

**OiChip** (height 34, radius 17): selected = primarySoft background, no border; unselected = transparent with 1 dp outline border. Padding start 12 (14 with no dot/icon), end 14, gap 7. Selected without dot: leading Check 16 (onPrimarySoft). Optional dot 9 circle. Label Count (unselected) or Button at 13 (selected), colour text / onPrimarySoft. Closable + selected: trailing Close 16.

**OiSectionHeader** — fill width, row, gap 8, centred. Optional leading icon. Title Section (18, Display SemiBold, text, one line, ellipsis). Count: Count×1.07 textFaint (shown only if > 0). Optional link at end: Button at 13.5 primary + ChevronRight 18 primary; padding 4 / 4, radius 8.

**OiTick** (select mode, not used in this spec's scope) — 26 circle.

**OiCheckbox** — 22 square, radius 6: checked = primary fill with Check 18 onPrimary; partial = primary fill with a 10×2 dash; empty = 2 dp textFaint border.

**PanelSwitch** (WritingSettings.kt; not used by library screens) — 44×26, radius 13. On: primary track, 20 dp onPrimary circle at the right, 3 dp inset. Off: field track with 1.5 dp outline ring, 18 dp textMuted circle at the left, 4 dp inset. Disabled: alpha 0.45.

**OiSwitch** does not exist in OiComponents.kt. Only PanelSwitch exists.

## 5. Landscape frame

- Row: left = sidebar (264 wide) or rail (88 wide); right = main area (weight 1, background bg).
- Main area horizontal padding: 32 (wide). Content width `cw` = main width − 64.
- Grid: `cols = max(2, floor((cw + 17) / (190 + 17)))`. Card width = (cw − 17×(cols−1)) / cols. Horizontal gap 17, vertical gap 16 (grid mode).
- Home preview count: `preview = cols ≥ 5 ? cols − 1 : 2×cols − 1`.
- Grid contentPadding: start/end 32, top 4, bottom 32.
- Top bar: padding start/end 32, top 26, bottom 18. Its children are spaced 0 on wide.

## 6. Sidebar (wide, not collapsed)

Column, width 264, full height, background sidebar, 1 dp outline line on the right edge. Padding start 16, end 16, top 22, bottom 16. Gap 4 between items.

1. **Brand row** — padding start 6, bottom 18; gap 10; vertically centred.
   - App mark image 34 dp (ic_app_mark drawable).
   - "Openink" in Brand, text colour, weight 1.
   - OiIconButton(LeftPanelClose, "Collapse the sidebar", size 36, transparent). Click → set sidebar collapsed.
2. **New button** — fill width, height 48, radius 14, background primary, shadow 10 (ambient and spot = primary). Padding start 16, end 14, gap 10.
   - Add icon 24 (onPrimary), label "New" LabelStrong onPrimary (weight 1), ExpandMore 20 onPrimary.
   - Click → open the New menu (§9). Spacer 14 below.
3. **Nav list** — column, scrollable, gap 4. Rows in this order:

| Label | Icon (outline / selected = filled) | Count shown | Click |
|---|---|---|---|
| Home | Home | none | go Home |
| All folders | Folder | top-level folder count | go All folders |
| All notebooks | MenuBook | all notebooks | go All notebooks |
| Recent | Schedule | none | go Recent |
| Favourites | Star | favourite notebooks | go Favourites |
| Tasks | Checklist | (out of scope) | (out of scope) |
| Graph | Hub | none | (out of scope) |

   - NavItem: height 44, fill width, radius 12, padding horizontal 12, gap 12, vertically centred. Icon 22.
   - Selected: background primarySoft; icon onPrimarySoft, filled; label LabelStrong onPrimarySoft.
   - Unselected: transparent; icon textMuted, outline; label Label text.
   - Count: Count style; textFaint (selected: onPrimarySoft at 70 % alpha). Shown only when count > 0.
   - Selected row: while inside a folder the "All folders" row is selected. While a tag filter is on, no row is selected.
   - Click (go page): clears the search, clears the tag filter, sets the page, and leaves any open folder.
4. Spacer 18.
5. **Tags header** — height 32, padding start 12, centred. "TAGS" Caps textFaint (weight 1); OiIconButton(Add, "Edit tags", size 32, icon 20, transparent). Click opens the tag manager (not read).
   - Empty: "No tags yet", Count×1.04 (13.5) textFaint, padding start 12 top 4.
   - Tag row: height 40, fill width, radius 12, padding start 16 end 12, gap 12, centred. Background primarySoft when selected, else transparent.
     - Dot 10 circle: tag colour, or textFaint if none.
     - Name: Body size (14.5) Medium, text (onPrimarySoft when selected), weight 1, one line, ellipsis.
     - Count: Count style textFaint.
   - Click: toggle this tag in the filter (multi-select). Leaves any open folder.
6. **Sync card** (layout slot; content out of scope) — fill width, radius 14, background field (error: danger at 12 % alpha with 1 dp danger border at 45 % alpha), padding 14 / 12, gap 12. Click opens Settings → Drive.
7. Spacer 6.
8. **Settings row** — NavItem, icon Settings, label "Settings", not selected. Click opens Settings; if an update is waiting, it opens Settings → About instead. When an update waits, trailing = "Update" text (Button at 12 sp, onPrimarySoft, background primarySoft, padding 9 / 3, pill radius) then an 8 dp primary dot, gap 8.

## 7. Rail (narrow or collapsed)

Column, width 88, full height, background sidebar, 1 dp outline line on right. Padding top 22, bottom 16. Items centred horizontally, gap 6.

1. Top: if wide (collapsed) → OiIconButton(LeftPanelOpen, "Show the sidebar", size 44, icon 24, transparent); click expands the sidebar. Otherwise the app mark at 38 dp.
2. Spacer 8.
3. **New button** (FAB): 56×56, radius 18, background primary, shadow 10 (primary). Add icon 28 onPrimary, description "New". Click opens the New menu with offset (66, −56), width 300.
4. Spacer 14.
5. Rail items (column, scrollable, gap 6), in order: Home, Folders, Notebooks, Recent, Favourites, Tasks, Graph, Tags.
   - RailItem: column, gap 4, padding 4 / 2 plus 6 bottom; pill 56×32, radius 16, centred icon 22; label below.
   - Selected: pill primarySoft; icon onPrimarySoft filled; label Button at 12 sp, text colour.
   - Unselected: no pill; icon textMuted outline; label Meta at 12 sp Medium, textMuted.
   - Label text: "Folders", "Notebooks" (short); others use the page name. "Tags" opens the tag manager.
6. Sync button (48) and Settings button (48, icon 24, transparent). Settings shows an 8 dp primary dot (top 10, end 10) when an update waits.

## 8. Top bar (above the grid)

Layout (wide): row, vertically centred, gap 10, padding 32 / 26 / 32 / 18.
- Left, only on a folder page: OiIconButton(ArrowBack, "Back", size 46, bg field, tint text). Then gap 4.
- Title column (weight 1):
  - Breadcrumb (folder pages only), scrolling row: "All folders", then each ancestor of the folder (top-down; the folder itself is not in the crumbs). Each crumb is Count-size 13 in primary, padding 2, radius 6 (clickable); each followed by ChevronRight 16 textFaint.
  - Title row, gap 10: folder icon 28 filled, folder colour tint (folder page only); title (ScreenTitle; folder page uses ×0.94 = 28.2 sp), one line, ellipsis, weight 1 (fill false); count (Section×1.1 = 19.8, textFaint) on All folders and Tagged; on folder pages the ⋯ folder menu (§10) at the end.
  - Subtitle (Recent, Favourites only): Body at 13.5, textMuted.
  - Picked tags row (wide, Tagged only): chips (closable, selected) and a "Clear" Button text (13.5 primary).
- Right (wide, normal): Sort pill, then view toggle (hidden on Home), then Select button.
- Right (wide, search active on Home): search field width 420 (320 otherwise), then a "Cancel" Text button (clears search).

**Title and count by page:**

| Page | Title | Count |
|---|---|---|
| Folder | folder name | none |
| Tagged | "Tagged" | number of results |
| Home | greeting (hour: 5–11 "Good morning", 12–16 "Good afternoon", 17–21 "Good evening", else "Good night"); "Search" when searching | none |
| All folders | "All folders" | top-level folder count |
| All notebooks | "All notebooks" | all notebooks |
| Recent | "Recent" | none |
| Favourites | "Favourites" | none |

**Search placeholders:** folder → "Search in {folder name}"; Tagged → "Filter tagged"; Home → "Search titles, handwriting, PDFs"; All folders → "Filter folders"; Recent → "Filter recent"; others → "Filter notebooks".

Search field width 320 wide; height 46.

**Sort pill** — OiPill height 46 (wide), padding start 14 end 12, gap 8. Icon (sort icon) 20 text, label Label at 14.0 text, ExpandMore 18 textMuted. Hidden on Recent and while searching on Home. Menu content width 240.
- Pill label: "Modified" / "Date created" / "Name A–Z" / "Name Z–A" / "Custom (drag)"; on All notebooks with "By folder" on, the label is "By folder" with FolderOpen icon.
- Sort icons: Modified = Schedule; Date created = CalendarAddOn; Name A–Z and Name Z–A = SortByAlpha; Custom = DragIndicator.

**Sort menu** (OiMenuLabel "SORT", then the five options in this order):
1. Last modified (Schedule)
2. Date created (CalendarAddOn)
3. Name A–Z (SortByAlpha)
4. Name Z–A (SortByAlpha)
5. Custom (drag) (DragIndicator)

Selected = current sort (highlight primarySoft). Click sets the sort and saves it.
On All notebooks only: divider, then "By folder" (FolderOpen) with description "Each folder in the order above" when on. Click turns grouping on or off.

**View toggle** — OiSegmented with GridView "Grid view" (index 0) and ViewAgenda "List view" (index 1). Hidden on Home (not searching, no tag filter).

**Select button** — OiIconButton(Checklist, "Select", size 46, bg field). It always shows (tap enters select mode, which is out of scope). Shows "Done" primary button with Check icon while selecting.

## 9. New menu and New dialogs

**New menu** — OiMenu, content width 284 (total 300), items in order:

| Label | Icon | Description | Tile bg (20 % alpha) | Icon colour | Action |
|---|---|---|---|---|---|
| Notebook | Description | Pages, like a paper notebook | #335C8DF6 | #86A8FF | New notebook dialog, kind Pages |
| Infinite canvas | AllOut | Endless space in every direction | #33B86EF0 | #C98AF5 | New notebook dialog, kind Canvas |
| Import PDF | PictureAsPdf | Write on slides, papers, books | #33F0616D | #FF8A92 | system file picker (PDF, multi) |
| Import folder | FolderOpen | Its subfolders, a notebook per PDF | #333DD68C | #5FE3A3 | system folder picker |
| *(divider)* | | | | | |
| Folder | CreateNewFolder | — | #33F59E42 | #FFB46B | New folder dialog |

Tiles are 40×40, radius 12, icon 22. Notebook/canvas/PDF items have a description, so label uses SemiBold 14.5; Folder has no description, so label is Medium 14.5. The new notebook or folder goes into the current folder (none on Home).

**New notebook** — OiDialog width 480.
- Title: "New notebook" (DialogTitle).
- Name: OiTextField, prefilled "Untitled notebook", all text selected, focused on open. Done key creates. Empty name disables Create.
- Kind control: row height 48, radius 24, background field, padding 4, gap 4. Two options, each height 40, radius 20, weight 1, centred:
  - "Pages" (Description icon 20) and "Infinite canvas" (AllOut icon 20).
  - Selected: primarySoft background, icon filled, label Button in onPrimarySoft. Unselected: transparent, icon textMuted, label Label (14.5) text.
- Layout row: height 36, radius 12, gap 10. Label "Page layout" (or "Background" for canvas) in Body textMuted. Then the template name, or a summary "{size} portrait|landscape · {paper colour} · {template}" (canvas: no size part), in LabelStrong, one line, ellipsis, weight 1. ChevronRight 22. Click opens the page-layout editor (not read).
- Quick templates row(s): QuickTemplates composable, not read.
- Save-in row, gap 10: Body textMuted "Save in", then FolderPicker pill (below).
- Actions: start = nothing; Cancel (Text) then Create (Primary, disabled when name blank).
- Create: trims name, saves kind and style, creates the notebook in the chosen folder, closes, and opens it.

**FolderPicker pill** — OiPill height 36, padding horizontal 10. Icon: Home 18 (no folder) or Folder 18 filled in folderIconColor. Label Label at 13.9 text, one line. ExpandMore 18. Menu width 300, max height 360, scrolling:
- OiMenuLabel "SAVE IN" (or the row's own label, e.g. "INSIDE").
- "Library (no folder)" (Home icon); selected when none.
- Divider (if any folders exist).
- Folder tree, depth-first, each indented depth × 18 dp; icon Folder filled in folderIconColor; selected = check.

**New folder** — OiDialog width 440.
- Title: "New folder".
- Name: OiTextField with leading Folder icon 24 filled, tinted folderIconColor of the chosen colour. Prefilled "New folder", selected, focused. Done key creates.
- Colour row, gap 10, centred: "Colour" (Body textMuted, weight 1), then six swatches and a wheel, each 28 dp.
- Swatches (hex, in order): #62A0FF (default; stored as no colour), #DD6BF5, #F2615D, #FF9A3D, #F2C230, #45C27A.
  - Selected swatch: 2 dp ring in text colour, plus Check at 18.5 dp (white, or #14151A when the swatch is light: 0.299 R + 0.587 G + 0.114 B > 0.6).
- Wheel: 28 circle with sweep gradient #FF5E5E → #FFD84D → #4DFF88 → #4DC3FF → #B44DFF → #FF5E5E. Click opens the folder colour picker ("Folder colour", ColorPickerDialog, not read).
- Inside row, gap 10: "Inside" (Body textMuted) then FolderPicker with label "Inside". Default: current folder.
- Actions: Cancel (Text), Create (Primary, disabled when blank). Create creates the folder (sets colour if one was picked), closes.

**Rename** — OiDialog width 440.
- Title: "Rename folder" or "Rename notebook".
- Name: OiTextField prefilled with the current name, all selected, focused. Done key saves trimmed (blank disables).
- Actions: Cancel (Text), Rename (Primary).

**Delete** — OiDialog width 440.
- Top: 48 circle, background #2EF0616D (#F0616D at 18 % alpha), Delete icon 24 in `danger`.
- Title: "Delete “{name}”?" (DialogTitle).
- Message: Body at 14.5 with line height 21.75 sp, textMuted.
  - Folder: "Its {1 subfolder | N subfolders} and {1 notebook | N notebooks} are removed from this tablet. With Google Drive sync or a notes folder on, a copy stays there for 30 days." (subfolder count = all nested folders under it.)
  - Notebook: "All its pages are removed from this tablet. With Google Drive sync or a notes folder on, a copy stays there for 30 days."
- Actions: Cancel (Text), Delete (Danger: #E5484D bg, white text).
- Before the dialog opens: if the item (or anything inside a folder) is locked, the device screen-lock prompt runs first.

**Move to** — OiDialog width 460.
- Title: "Move “{name}”"; subtitle "Pick a folder".
- Body box: background bg, radius 16, padding 6. First row "Library (no folder)" (Home icon 20, textMuted), then the folder tree in a list (max height 330, scrolling).
- Row (MoveRow): fill width, radius 12, padding start (12 + depth × 22), end 12, vertical 8, gap 10. Chevron button 24 (only for folders with children): ExpandMore (open) or ChevronRight (closed), textFaint, 18. Folder icon 20 filled in folder tint. Name in Label (14.5), one line, ellipsis. "Here now" (Meta textMuted) on the item's current folder.
- Picked: primarySoft background, onPrimarySoft text, Check 20 at the end.
- Disabled rows (the item itself, its subtree when moving a folder, and the current folder): alpha 0.45, not clickable. Tree opens along the path to the current folder.
- Actions: start = "New folder" Text button with CreateNewFolder icon (opens a name dialog "New folder in {parent}", confirm "Create", leading Folder icon 22 filled). Then Cancel (Text) and "Move here" (Primary; disabled until a row is picked).

## 10. Cards and rows

**Folder card** (grid cell width; height 132)
- Box: fill width, height 132, radius 18. Background card with diagonal gradient (top-left → bottom-right) from folder colour α0.24 to α0.04. Border 1 dp outline.
- Folder colour: first colour-bearing tag's colour, else the folder's own colour, else #62A0FF.
- Papers (only when the folder has items): bottom-right box 64×56. Back sheet 38×52 at offset (18, 12), rotated −10°, white at 35 % alpha, radius 3. Front sheet 38×52 at (10, 16), rotated +6°, shadow 4, white at 92 % alpha, radius 3.
- Content: padding start 16, end 8, top 12, bottom 14; column.
  - Top row: Folder icon 30 filled in folderIconColor (folder colour lerped 22 % toward white); weight spacer; ⋯ button (MoreHoriz, size 32, icon 20, transparent, desc "More options for {name}").
  - Spacer (weight 1).
  - Name: LabelStrong × 1.03 (15.5), max 2 lines, ellipsis, end padding 52.
  - Meta: Meta 12.5 textMuted, one line: "Empty" | "1 item" | "N items".
- Click → open folder. Long-press then drag: reorders (on folder pages and All folders, when not searching or tagged). Dropping onto the middle 30–70 % of another folder moves it into that folder. Dragged item scales 1.06, shadow 16. Reorder sets sort to Custom.

**Notebook card** (grid cell width; cover height = width × 236 / 198)
- Column, fill width, gap 10.
- Cover: aspect 198:236, radius 16, background desk.
  - Pages notebook: first-page thumbnail, fit, padding horizontal 22 vertical 12, shadow 6, radius 3.
  - Canvas notebook: thumbnail, crop to fill.
  - Locked: Lock 40 textMuted, centred (no thumbnail shown).
  - Badges (10 inset):
    - Canvas: top-start, "Canvas" with AllOut icon.
    - Original-PDF link: top-start, "Original PDF" with Link icon (Error icon when the link is broken).
    - Badge: height 24, radius 12, background #CC14151A, padding start 6 end 8, gap 4; icon 15 white, label Caps at 11.0 white (text as written, not uppercased). Letter-spacing: default.
    - Favourite: top-end, 26 circle, background #CC14151A, Star 16 filled OiAccent.Star.
- Under the cover: row, padding start 4.
  - Column (weight 1, gap 3): title (CardTitle 14.5, text, one line, ellipsis); meta row (gap 6): colour dot 8 (first tag colour, if any), then meta text (Meta, textMuted, max 2 lines, ellipsis).
  - ⋮ button (MoreVert, size 32, icon 20, transparent, desc "More options for {title}").
- Meta text: "Canvas · {time}" | "{n} page(s) · {time}" (singular "1 page") | "Edited {time}" while the page count is unknown.
- Time = relativeTime, first letter lower-cased: "just now" (< 1 min), "N min ago" (< 1 h), "N h ago" (today), "yesterday", short weekday (2–6 days), "3 Dec" (this year), "3 Dec 2025" (older).
- Click → open notebook.

**Dashed "New" card** (New folder / New notebook; cell width)
- Box: radius 18, dashed 1.5 dp outline stroke (dash 6 on, 5 off), no fill. Centred column, gap 8: icon 28 (textMuted), label at 13.9 textMuted.
- Folder: fixed height 132, icon CreateNewFolder, label "New folder", opens New folder dialog.
- Notebook: aspect 198:236, icon NoteAdd, label "New notebook", opens New notebook dialog.
- Shown on Home (both), on folder pages (both, grid mode, not searching). Not on All folders, All notebooks, Recent, Favourites.

**List header** (list mode, not on Home, Recent, or while searching)
- Row, fill width, height 34, radius 12, background card, padding horizontal 20, gap 16, bottom margin 10. Leading spacer 44.
- NAME: Caps; primary when sorting by name (with ArrowUpward for A–Z or ArrowDownward for Z–A, 14), else textFaint. Click toggles A–Z ↔ Z–A (first tap sets A–Z).
- Wide only: "TAGS" (width 170) and "PAGES" (width 64), Caps textFaint.
- Date (width 120): "MODIFIED" or "CREATED" (Created when sorting by date created). Primary with ArrowDownward 14 when sorting by date; textFaint otherwise. Click while sorting by name or custom → sort by modified.
- Trailing spacer 28.

**Notebook list row** (height 68, padding horizontal 12, gap 16, centred)
- Thumbnail 44×52, radius 8, background desk. Image top-start, padded start 7 top 6. Locked: Lock 20 centred.
- Title block (weight 1, gap 2):
  - Title row (gap 8): title LabelStrong, one line, ellipsis, weight 1 (fill false). Canvas: small badge (height 20, radius 10, field background, padding start 5 end 7, gap 3; AllOut 13 + "Canvas" in Meta at 11 sp textMuted). Favourite: Star 16 filled OiAccent.Star.
  - Second line: Meta textMuted, one line, ellipsis. Folder path ("A › B", or "Not in a folder"), or "Infinite canvas"/"Edited {time}" on folder pages, or a search snippet.
- Wide only:
  - Tags block (width 170, gap 6): first tag as a pill (height 24, radius 12, field background, padding start 8 end 10, gap 6; dot 8 + Meta Medium text), then "+N" (Meta textFaint) if more.
  - Pages (width 64): Body at 13.5 textMuted, count or "—" when unknown.
- Date (width 120): Body at 13.5 textMuted, one line (relative time).
- ⋮ button (32).
- Divider: 1 dp outline, inset 8 each side, on all rows except the last.
- Rows: background card; first and last row use radius 18 corners. No outline border on the group.

**Folder list row** (height 68, padding horizontal 12, gap 16)
- Icon tile 44 radius 12, background folder colour at 20 % alpha; Folder 24 filled in folderIconColor, centred.
- Column (weight 1, gap 2): name LabelStrong one line ellipsis; meta Meta textMuted one line. Meta = "in {path}" on All folders and in search results, else item count.
- Date (width 110): Body at 13.5 textMuted, relative time of last change.
- ⋮ button (32) then ChevronRight 20 textFaint.
- Click → open folder. Divider as above.

**Recent card** (on Home "Jump back in")
- Row, height 84, radius 18, background card, border 1 dp outline, padding 10, vertically centred.
- Thumbnail 64×64, radius 12, background desk. Image top-start, padded start 8 top 6, clipped to radius 3. Locked: Lock 24 textMuted centred.
- Gap 14. Column (weight 1, gap 2):
  - Title: CardTitle at 15 sp, one line, ellipsis.
  - Path: Meta textMuted, one line, ellipsis ("Not in a folder" or "A › B").
  - "Edited {time}": Edit icon 13 primary, then Meta Medium primary, padding top 3.
- Click → open notebook.
- Row of cards: horizontal scroll, gap 16. Card width = (cw − 32)/3 when cw ≥ 960, else 342.

## 11. Page contents (wide)

| Page | Content, in order |
|---|---|
| **Home** | (1) "Jump back in" header (link "See all" → Recent), top padding 6, then spacer 10. Recent cards: `settings.recentNotebooks` (existing ones), first 3; if none, the 3 most recently modified notebooks. (2) "Folders" header: count = top-level folders (shown if > 0); link "All N folders" when N > preview → All folders. Then the first `preview` top-level folders in current sort, then the New folder dashed card. Spacer 10. (3) "Notebooks" header: count = all notebooks; link "All N notebooks" when N > preview → All notebooks. Then the first `preview` notebooks in current sort, then the New notebook dashed card. (Tasks due today are skipped.) |
| **Folder** | Header "Folders" with count (shown if subfolders exist or grid mode); subfolder cards; New folder dashed card (grid, not searching); spacer 10; header "Notebooks" with count; notebook cards in current sort; New notebook dashed card (grid). Empty folder: empty state (§12). |
| **All folders** | Top-level folders only, in current sort (all depths while searching). With name sort (A–Z or Z–A): letter headings (Section, primary, top padding 8) grouped by first letter ("#" for non-letters) and an A–Z jump strip at the right edge (shown when > 12 folders: column with field background, radius 12, padding 8 / 4, Caps textMuted letters, each scrolls to its group). No New cards on this page. |
| **All notebooks** | Flat grid in current sort. With "By folder" on: groups in order (Not in a folder first, then folders in tree order). Group header: unfiled = Inbox icon "Not in a folder" + count; folder = Folder icon filled (folder tint) + prefix "A › " + name + count + "Open folder" link. Header top padding 8. |
| **Recent** | Notebooks in the order opened (newest first), no sort menu, no count. Subtitle "Notebooks you opened, newest first". |
| **Favourites** | Favourited notebooks in current sort. Subtitle "Starred notebooks, wherever they are". Hint row when non-empty: field pill, radius 14, padding start 14 end 16 top 12 bottom 12, gap 10; Star 20 OiAccent.Star + "Star a notebook from its ⋮ menu to keep it here" in Body at 13.5 textMuted; top margin 12. |
| **Tagged** (tag filter on) | Header "Folders" (count) + folder cards that have a selected tag; header "Notebooks" (count, top padding 16) + notebook cards with a selected tag. Search field filters these. Empty: tag empty state (§12). |
| **Search on Home** | Count line: "N match(es) for “{q}”" (Body textMuted; empty when 0). "In titles" header (Title icon) with titles that match, as list rows. "Inside notebooks" header (Draw icon) with count, as list rows with match snippet (text around the first hit, up to ~70 chars, with "…" and "p. N ·" prefix, "+N more"). Feature strip is skipped. |

Sorting rules: MODIFIED = newest modified first; CREATED = newest created first; NAME_ASC / NAME_DESC by natural name order; CUSTOM = saved position, then created date.

## 12. Empty states

All use EmptyBlock: centred column, padding 36 vertical / 24 horizontal, gap 10. Icon tile 64×64, radius 20, icon 34 filled. Title Section×1.05 (18.9, text). Hint Body textMuted, centred. Buttons row: top padding 8, gap 10.

| Where | Icon (tile bg / icon colour) | Title | Hint | Buttons |
|---|---|---|---|---|
| Home, library completely empty | (welcome art: 2 pages and app mark, see below) | "Welcome to Openink" (DialogTitle × 1.1) | "Start a notebook to write by hand, or bring in a PDF to write on." (Body at 14.5) | New notebook (Primary, NoteAdd); Import PDF (Secondary, PictureAsPdf); New folder (Text, CreateNewFolder). Then the notes-folder welcome (not read), then "Tip: share a PDF from any app to Openink to import it" (Meta at 13, textFaint). |
| Folder, empty | FolderOpen (folder colour at 18 % alpha / folderIconColor) | "This folder is empty" | "Add a notebook, or drag notebooks here from another folder." | New notebook (Primary, NoteAdd); Folder (Secondary, CreateNewFolder). Top padding 40. |
| All folders, none | Folder (field / textMuted) | "No folders yet" | "Folders keep your notebooks together." | New folder (Primary, CreateNewFolder) |
| All notebooks, none | MenuBook (field / textMuted) | "No notebooks yet" | "Start one with the New button." | — |
| Favourites, none | Star (field / OiAccent.Star) | "No favourites yet" | "Star a notebook from its ⋮ menu to keep it here." | — |
| Recent, none | Schedule (field / textMuted) | "Nothing opened yet" | "Notebooks you open show up here." | — |
| Tagged, none | Sell (field / textMuted) | "Nothing with these tags yet" | "Add tags with ⋯ → Tags… on a folder or notebook." | — |
| Search, no match | SearchOff (field / textMuted) | "Nothing matches “{q}”" | "Titles, folder names, typed text and PDF text were searched." | Only if handwriting search is off: primarySoft pill (radius 14, padding 14 / 10, gap 8), Draw 18 onPrimarySoft + "Turn on handwriting search in Settings to find written words" (13 sp onPrimarySoft). |

**Welcome art** (200×150 box): a primarySoft 140 dp circle at (30, 10); a white 55 % alpha page 70×96 rotated −10° at (62, 30); a white page 70×96 rotated +5° at (70, 26) with shadow 10, padding start/end 10 and top 18, holding a blue bar #3B5BDB 34×3, three grey #C9D2E6 lines 2 dp high, one short line 30×2; the app mark 44 at (128, 90).

## 13. Context menus (⋯ folder, ⋮ notebook)

OiMenu, content width 260, offset (0, 6), default. Each item closes the menu before acting.

**Folder** (⋯):
1. Colour block, padding 8 / 8, gap 8:
   - If the folder has a tag with a colour: "Colour from tag “{tag}”" (Meta textMuted) with a 12 dp dot and gap 10, padding 12 / 10. No picker shown.
   - Else six swatches (24 dp, same rules as §9) and a wheel (24 dp) that opens the folder colour picker. Picking a swatch sets the colour (blue = none).
2. Divider.
3. Tags… (Sell)
4. Rename (Edit)
5. Move to… (DriveFileMove)
6. Divider.
7. Delete folder (Delete icon, danger).

**Notebook** (⋮):
1. Add to favourites / Remove from favourites (Star, tint OiAccent.Star).
2. Tags… (Sell)
3. Divider.
4. Rename (Edit)
5. Move to… (DriveFileMove)
6. Remove lock (LockOpen) if locked, else Lock… (Lock). Lock dialog not read.
7. Export… (IosShare). Export dialog not read.
8. Divider.
9. Delete (Delete icon, danger).

Each item: OiMenuItem as in §4.

## 14. Click summary

| Element | Click |
|---|---|
| Folder card / list row | open folder (clears search and tag filter) |
| Notebook card / row | open notebook; if a search is active, jump to the match |
| Nav item | go to that page (clears search and tag filter) |
| Tag row | toggle tag filter |
| Back button | go to parent folder (or Home-level if none) |
| Breadcrumb crumb | open that folder (or All folders) |
| "See all" / "All N …" link | go to Recent / All folders / All notebooks |
| "Open folder" link | open that folder |
| Sort pill / sort item | open sort menu / set sort |
| View toggle | grid (0) / list (1) |
| New button (sidebar or FAB) | open New menu |
| "New folder" / "New notebook" dashed card | open the matching dialog in the current folder |
| Empty-state buttons | as in §12 |

## 15. Not determined (not read or not in the five files)

- `QuickTemplates` (row of template choices in New notebook) and `PageStyleEditor` (page/canvas layout editor): not read.
- `ColorPickerDialog` (folder colour wheel), `TagPickerDialog`, `TagsManagerDialog`, `LockDialog`, `ExportDialog`, `ExportManyDialog`: not read. The Tags, Lock and Export menu items open them.
- `LibraryRepository` details: `itemCount`, `folderModifiedAt`, `sortedTags`, `tagUseCount`, `setOrder` and move/rename semantics are used but not read. Folder "Items" count is therefore not defined here.
- Thumbnails and page counts come from the notebook store (files on disk); the Rust port needs its own source for them.
- `hoverName` / `HoverNames.kt` (desktop tooltip behaviour): not read.
- `NotesFolderWelcome`, `FeatureStrip`, `FocusTopButtonWired`, `StatsTopButton`, `FocusSideCardPopup`, `TasksPage`, `GraphPageWired`, `SelectionBar`: referenced, not read, out of scope.
- The dialog scrim (dim behind dialogs): `OiDialog` sets none, so Compose's default applies; `Oi.colors.scrim` exists but is not used by these files.
- Exact `Sym.kt` codepoints: not copied (names are enough for this spec).
- Caps letter-spacing in the badges: `letterSpacing` is copied from Meta (unset), so badges use default letter-spacing. Confirm if the port needs 0.08 em there.
- Sync card content and state strings (Off / Syncing / Synced …): out of scope.
- Locale: date and weekday formats use the device locale (`Locale.getDefault()`).
