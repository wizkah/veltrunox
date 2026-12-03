# Veltrunox – Design Specification v0.1

**Status:** working draft for the first UI implementation
**Audience:** developers and AI coding agents
**Platform:** responsive browser client; a later native app is not anticipated
**UI language:** German and English in the first version; strings come from a catalogue, none are hard-wired (D-21)
**Companion file:** [`design-tokens.json`](design-tokens.json)

> **How binding is this?** Every rule carries one marker. **[B] confirmed** (product requirement or confirmed design decision), **[V] proposal v0.1** (concrete, testable starting values to be validated on a device), **[O] open** (must not be decided implicitly by an implementation). Where this text and a mockup disagree, this text wins.

## 1. Purpose, boundaries, goals

Veltrunox is a shared remote control for band rehearsals. One playback instance on the server drives the sound system of the rehearsal room. Browser clients **do not play audio themselves** [B]; they show the shared state and change it according to their rights [B].

### 1.1 UX goals [B]

1. A marked position or region plays with **at most two actions**, ideally one.
2. A first-time user finds the way to play a region without instructions.
3. Touch operation works in a loud rehearsal, often one-handed and in dim light.
4. All clients see what is playing and can follow changes made by others.
5. Allowed actions are clearly visible; **actions a user may not perform are hidden**, not merely greyed out.
6. Loading, offline, error and analysis progress have distinct, understandable states.

### 1.2 Out of scope [B]

Server architecture, audio processing, analysis algorithms, real authorization, backup, network latency, audio streaming to clients, cutting or editing audio (no DAW features; the practice mix of stems in section 5.7 is not production). This document defines UI expectations, not their technical implementation.

### 1.3 Scope of v0.1 [B]

- The library is a **large song list** (recordings). There are **no setlists** and no separate "Songs" screen.
- There is **no admin area** in the navigation for now. Upload and management actions appear where they apply (library, recording details) when the user has the right.

## 2. Principles

| ID | Rule | Status |
|---|---|---|
| P-01 | Waveform and transport are the visual centre of the player; the transport stays in the same place on every main page (section 4.4). | [B] |
| P-02 | The play button is immediately recognizable as the primary action. | [B] |
| P-03 | Label and region are different marker types. | [B] |
| P-04 | The waveform is never covered by full-area region overlays. | [B] |
| P-05 | Overlapping regions are shown in separate lanes. | [B] |
| P-06 | Non-overlapping regions may share a lane. | [B] |
| P-07 | Only the region selected for editing shows large end handles. | [B] |
| P-08 | No interrupting dialogs for ordinary playback actions. | [B] |
| P-09 | All essential functions work without hover and with touch. | [B] |
| P-10 | Local view control (zoom, scroll) and shared playback are separate concepts. | [V] |
| P-11 | State changes are conveyed by text or icon **and** colour. | [V] |
| P-12 | Deleting asks for confirmation; ordinary playback does not. | [B] |

### 2.1 Terminology [B]

- **Recording:** a server-side audio file; appears in the library.
- **Playhead:** the current global playback position.
- **Label:** a point marker with a single time position and an editable name. **No end value.**
- **Region:** a named time range with start and end.
- **Lane:** a display row for regions, outside the waveform.
- **Marker:** umbrella term for label or region.
- **Stem** (German "Spur"): one audio track separated from a recording. "Stems" (German "Spuren") is also the name of the page that manages them (section 5.7).
- **Mix:** the volume, solo and mute of the stems, and the sound that results from them.
- **Loaded recording:** the recording selected for shared playback, as opposed to one merely shown in the library's details.
- **Transport bar:** the area with the loaded recording and its playback controls (section 4.4).
- **Stem set:** the stems of one separation model, or of an imported package, of a recording. A recording may have several; one is selected.
- **Original values:** automatically analysed tuning, key and tempo; they stay visible as a reference where known.
- **Play mode:** what happens at the end of a region (section 5.3).

## 3. Foundations

### 3.1 Colour

Dark, logo-inspired: very dark background, teal/cyan for data and secondary emphasis, warm orange for primary interaction [B]. Exact hex values are [V] and live only in `design-tokens.json`.

| Semantics | Token | Start value [V] | Use |
|---|---|---|---|
| Background | `color.canvas` | `#071519` | page background |
| Surface | `color.surface` | `#102A30` | cards and panels |
| Raised surface | `color.surfaceRaised` | `#16353B` | menus, dialogs, popovers |
| Primary action | `color.action` | `#FF9D16` | play, primary actions, selected region |
| Waveform/accent | `color.accent` | `#14C5C9` | waveform, focus context, secondary information |
| Soft accent | `color.accentSoft` | `#65E2DC` | labels, detail markers |
| Text | `color.textPrimary` | `#F5F8F8` | body text and headings |
| Secondary text | `color.textSecondary` | `#B9CED1` | metadata and explanations |
| Success | `color.success` | `#34D399` | connected, positive feedback |
| Warning | `color.warning` | `#FDBA74` | hints and limit warnings |
| Error | `color.error` | `#FB7185` | errors, destructive feedback |
| On action | `color.onAction` | `#071519` | text/icons **on** orange or cyan fills |

Rules:

- [V] Dark text and icons on fully orange or cyan buttons; no white text on cyan.
- [V] Selected region = orange; ticked regions = soft accent. Other regions take the colour of the first term of the **region colour list** that their name starts with (case ignored; "Verse 2" is a "Verse", "Versus" is not), otherwise a muted teal/blue tone. The list is kept on the server for everybody and edited in the settings (section 9.8); it starts with the terms of the automatic region creation (Intro, Verse, Chorus, Bridge, Break, Inst, Solo, Outro). Colour stays a hint and never the only carrier of meaning.
- [V] Control state (on/off/inactive) is also conveyed by shape, icon and text.
- [V] Target **WCAG 2.2 AA** for text, focus and interactions; verify contrast in a real browser, not only on the palette.

### 3.2 Typography and icons [V]

| Element | Start value |
|---|---|
| Typeface | `Inter` (bundled with the app), then system-UI fallbacks |
| Body | 16 / 24 px, weight 400 |
| Secondary | 14 / 20 px, weight 400–500 |
| Section title | 20 / 28 px, weight 600 |
| Screen title | 24 / 32 px, weight 700 |
| Numeric transport values | 16–20 px, tabular figures |
| Icons | one plain outline set, mostly 20–24 px |

No essential label below 14 px in normal mobile use. Time values, labels and metadata stay usable at 200 % zoom.

### 3.3 Space, geometry, targets [V]

| Token or rule | Start value |
|---|---|
| Spacing grid | base 4 px; steps 4 / 8 / 12 / 16 / 24 / 32 |
| Radius small / medium / large | 8 / 12 / 16 px |
| Panel border | 1 px, low contrast but visible |
| Minimum touch target | 48 × 48 px for core controls |
| Primary play button | 64 × 64 px or larger |
| Region handle, visual | about 10–14 px wide; hit area at least 48 px |
| Status/overlay transitions | 120–180 ms, functional and subtle |
| Reduced motion | respect `prefers-reduced-motion` |

Hit area and visible handle are separate. Large invisible hit areas must not uncontrollably cover each other near closely spaced markers; use selection/precision mode then.

### 3.4 Responsive layout [V]

| Viewport | Width | Layout |
|---|---|---|
| Mobile | 0–599 px | One column: waveform and "set label here" first, transport bar above the bottom navigation; marker list as its own view or bottom sheet; the Playback / Mix panel condensed |
| Tablet | 600–1023 px | More room for the waveform; collapsible side list; keep large touch targets |
| Desktop | from 1024 px | Transport bar below the navigation; player with waveform, markers beside it and the Playback / Mix panel below; library as list plus detail panel |

Rebuild the layout by content; do not merely scale desktop elements down. No horizontal page scrollbar for the main view; horizontal scrolling inside the time axis is fine.

## 4. Information architecture

### 4.1 Main paths [B]

```text
Login / first start
  ├── Sign in
  ├── Guest access (only when enabled)
  └── Set up first admin (initial state only)
        ↓
Library (song list)  ⇄  Player
    │                     └── Markers (labels + regions)
    └── Recording details (upload and management where permitted)

Settings (gear in the top bar, not in the navigation): server, users and guest access,
known servers of the sync, analysis, region colours
```

### 4.2 Navigation [V]

- Desktop: compact top navigation **Player / Stems / Library**; at its end the version of the app and the global status area (section 7.3), always visible. Where the status area takes much room, the tabs scroll instead of running under it.
- Mobile: bottom navigation **Player / Stems / Library**, with enough clearance from the device edge.
- [B] While no recording is loaded, only the library can be chosen; Player and Stems are shown as unavailable. If the loaded recording goes away, the library shows.
- The library is the way to find a recording; a direct play entry loads and plays it in one step, once the recording's state allows it, and stays in the library (the transport bar shows what plays).

### 4.3 Rights as UI capabilities [B]

| Action | User | Admin | Guest |
|---|---|---|---|
| Play / navigate | yes | yes | yes |
| Create and edit labels / regions | yes | yes | yes |
| Tempo / pitch / volume | yes | yes | yes |
| Upload a recording | yes | yes | yes |
| Export bookmarks (one recording or the library) | yes | yes | yes |
| Import bookmarks | yes | yes | yes |
| Make and revoke own API tokens | yes | yes | no |
| Change own password | yes | yes | no |
| Manage recordings (rename, metadata, delete) | no | yes | no |
| Mix stems; choose the stem set; export a stem package | yes | yes | yes |
| Split, create regions, import and delete stems | no | yes | no |
| Download and delete the models of the analysis | no | yes | no |
| Manage users, switch guest access | no | yes | no |
| See and forget the servers that have synced with this one; switch "Visible on the network" | no | yes | no |

Peers are set up and syncs are started only in the desktop application, by its local owner (section 9.9).

A guest has the rights of a user without signing in and exists only while the admin has enabled guest access. The rows "manage recordings", "export bookmarks", "import bookmarks", "API tokens" and "change own password" are [V] (the product rules do not name them); importing needs the same right as editing labels and regions, and a guest has no account to hold tokens or a password. The UI receives **effective capabilities**; disallowed actions do not appear. Real authorization is outside this document.

### 4.4 Transport bar [B for presence and functions, V for arrangement]

One bar with the loaded recording and its controls is shown on **Player, Stems and Library**, always in the same place for a given layout [B]. No page repeats these controls.

```text
Wide:
│ Title                 │ ⏮ ▶ Mode │ overview waveform │ 1:12 / 3:14 │ [Original|Mix] │ Volume │
│ Key · bpm · length    │          │                   │             │                │ button │
```

| Element | Behaviour | Status |
|---|---|---|
| Recording | Title, key, tempo and length of the loaded recording; tapping it opens the player | [V] |
| Key and tempo | The values that **sound now**; highlighted, not by colour alone, when they differ from the original values. Unknown values are left out | [V] |
| Transport | The buttons and play mode of section 5.3 | [B] |
| Overview waveform | The whole loaded recording with its playhead; tap and drag set the position as in section 6.5, without zoom or markers. Until the analysis delivers a waveform, a plain position line that can be used the same way | [B] |
| Time | Position and length | [B] |
| Original \| Mix | Two-way switch between the original recording and the stem mix; both choices are visible and the active one is marked. "Mix" is disabled for a recording without stems, with the reason in words | [B] |
| Volume | A button that shows the state and opens an upright slider for the shared output volume at the right edge of the screen (section 5.6); a tap beside it or Escape closes it | [B] |

- [B] Without a loaded recording the bar says so and disables all playback controls; the library is then the only place (section 4.2). Without a server connection the controls are disabled as well (section 7.3).
- [V] From 1200 px window width everything stands in **one row**, the waveform between transport and time. Below that the waveform takes a second row of the bar.
- [V] Desktop and tablet: below the top navigation. Mobile: **above the bottom navigation**, with title, play and "Original | Mix" in one row and the waveform below; volume and play mode open on tapping.
- [V] The space bar toggles play and pause on all three pages, except while a text field or another control that uses it has the focus.

## 5. Player

### 5.1 Desktop structure [B for functions, V for arrangement]

```text
┌──────────────────────────────────────────────────────────────────────┐
│ Logo   Player  Stems  Library        v1.2.0  ● Connected   4 clients │
├──────────────────────────────────────────────────────────────────────┤
│ Transport bar (section 4.4)                 [subtle remote notice]   │
├──────────────────────────────────────────┬───────────────────────────┤
│ Time ruler + label row                   │ Markers                   │
│ ┌──────────────────────────────────────┐ │ ▶ Entry    00:25          │
│ │ Waveform / playhead / zoom / scroll  │ │ ▶ Verse    00:10–01:07    │
│ └──────────────────────────────────────┘ │ ▶ Chorus   00:40–01:32    │
│ Region lanes (overlaps stacked)          │ ▶ Break    01:25          │
│ [Playback | Mix]        [Set label here] │ [Filter: All/Labels/Reg.] │
│ Panel of the chosen tab                  │                           │
└──────────────────────────────────────────┴───────────────────────────┘
```

Below the waveform a two-way switch chooses what the panel shows [B]:

- **Playback** (German "Wiedergabe"): tempo (section 5.4) and pitch (section 5.5).
- **Mix:** one vertical channel strip per stem of the selected set with name, volume, **Solo** and **Mute** (rules in section 5.7).

Rules for the switch:

- [B] The chosen tab is local to the client; the values are shared state (section 7.1).
- [V] Both panels have the same height, so that switching does not move the waveform.
- [V] A tab whose hidden content differs from the original (tempo or pitch changed; a stem turned down, muted or soloed) carries a mark with a text alternative.
- [V] "Mix" stays available for a recording without stems and then says so, with the way to the Stems page.
- [V] While "Original" is chosen, the strips stay visible but inactive; the switch in the transport bar says what plays, without a further hint.
- [V] More stems than fit side by side scroll horizontally inside the panel.

Connected clients are shown as a number only, not by name (D-16).

### 5.2 Mobile structure [V]

```text
┌──────────────────────────────┐
│ Logo             ● Connected │
│ [Remote notice, only if needed]│
│ Time ruler / label chips     │
│ Waveform + playhead          │
│ 1–2 region lanes     [+ more]│
│ [− Zoom] [+ Zoom] [Snap]     │
│ [+ Set label here]           │
│ [Open markers]               │
│ [Playback | Mix]             │
│ Panel of the chosen tab      │
├──────────────────────────────┤
│ Title  [▶] [Original|Mix]    │
│ overview waveform            │
│ Player  Stems  Library       │
└──────────────────────────────┘
```

With many regions, small displays show **at most two lanes by default**; "All regions" expands the view [B]. The settings panel may sit below the immediate playback area [B].

### 5.3 Transport and direct actions

| Interaction | Behaviour | Status |
|---|---|---|
| Play / Pause / Stop | Large, clearly stateful buttons; synchronized across clients | [B] |
| Play mode | A three-state toggle next to the play button (below) | [B] |
| Tap a label in the waveform | **Immediately** jump there and play | [B] |
| Tap a region name / play icon | **Immediately** play the region from its start | [B] |
| Play in the marker list | The same action for both marker types | [B] |
| "Set label here" | **One action** creates a label at the playhead; the name can be edited later | [B] |
| Create a region | Two ways: choose the "Region" button, then drag a time range in the waveform (**two steps**); or open the region form (name, start, end) and confirm | [B] |
| Long-press label/region | Context actions (rename, edit, delete) according to rights | [B] |
| Open a recording from the library | Loaded for everybody and shown in the transport bar; started directly on an explicit play (section 8.4) | [V] |

**Play mode [B]** has three states and is part of the shared playback state:

| State | Behaviour |
|---|---|
| Play to end | Playback continues to the end of the recording, also after a region end |
| Play to region end | Playback of a region stops at the region end |
| Loop | A region plays repeatedly between its start and end |

The icon, a text label and the state colour must show the active state; tapping cycles through the states. The mode always starts as "play to end" (also after another recording is selected) and only has an effect when a region is played. Playing from a label, a free position or the play button always runs to the end of the recording. After "play to region end" has stopped at a region end, a new play runs on to the end of the recording; the region is played again by tapping it. The server side is described in ADR-010.

### 5.4 Tempo [B]

- Setting **0.5× to 2.0×**; initial value [V] 1.00×.
- Shown as a factor with an easily readable value, plus an optional target bpm.
- A target bpm derives a factor only when an analysed original bpm is available: `factor = target bpm / original bpm` [V].
- If the value falls outside `[0.5, 2.0]`, show an **explicit notice**. [V] In v0.1 an invalid target is not adopted; the entry stays visible for correction.
- Without a known original bpm, do not pretend a valid bpm conversion; the factor control stays standalone.

### 5.5 Pitch [B]

- Show and change the current **tuning in Hz** and the **key** separately.
- Show the analysed original values right away as a reference (for example "Original A = 440.0 Hz", "Original E major").
- If original values are missing, show "Not analysed yet" or "Unknown" instead of made-up values [V].
- The separate fields must not imply that tuning (Hz) and key are the same thing.

### 5.6 Volume [B]

A volume control belongs to the shared playback state. Every client shows the current value and any client may change it. It sits in the transport bar (section 4.4), apart from the play buttons, and applies to the original and the stem mix alike.

### 5.7 Stems and mix [B for the behaviour, V for the arrangement]

The Stems page (German "Spuren") manages and checks the stems of the loaded recording. The mix can be set here and in the player's "Mix" tab (section 5.1); transport, volume and "Original | Mix" are in the transport bar. The page has no tempo or pitch panels.

```text
┌──────────────────────────────────────────────────────────────────────┐
│ Transport bar (section 4.4)                                          │
├──────────────────────────────────────────────────────────────────────┤
│ [Set ▾][🗑] [Split ▾] [Create regions] [Import] [Export]    [+][−][↔] │
├───────────────────────┬──────────────────────────────────────────────┤
│ Drums  ──●── [S][M]   │ ▁▃▇▂▁▃▇▂ waveform │                         │
│ Bass   ────● [S][M]   │ ▂▂▃▃▂▂▃▃          │                         │
│ Vocals ─●─── [S][M]   │    ▃▅▆▃    ▅▆     │ one playhead            │
│ Other  ──●── [S][M]   │ ▃▃▃▄▃▃▃▄          │                         │
└───────────────────────┴──────────────────────────────────────────────┘
```

- [B] One lane per stem, stacked, all on the same time axis with **one** playhead through all lanes. Zoom, scroll, tap to set the position and scrubbing behave as in section 6.
- [B] Left of each waveform: name, volume control, **Solo** and **Mute** toggles. They set the same mix as the strips of the player's "Mix" tab.
- [B] With any solo only soloed stems sound; mute wins over solo. A silent lane or strip is dimmed and says why.
- [B] "Original | Mix" (section 4.4) is the only switch between the original recording and the stem mix. With "Original", volume, Solo and Mute stay visible but inactive, without a further hint.
- [B] The switch, volume, solo and mute are shared state (section 7.1) and are stored with the recording.
- [B] A recording keeps one stem set per model until it is deleted. The set picker shows which set plays and changes it for everybody; changing it, or a new or deleted set, resets volumes, solo and mute, while "Original | Mix" stays as chosen as long as a set remains. Only when the last set is deleted does the recording go back to "Original". The page shows and exports the selected set; the "Mix" tab shows its strips.
- [B] "Split" offers only the models the server can split with now, each named with its stems; a model whose set exists is shown disabled. Where an analysis program is set up but no model can be used, "Split" is disabled and says why; for the admin the reason points to the models in the settings (section 9.8). Without an analysis program "Split" does not appear. Several recordings are split from the library (section 8.5).
- [B] "Create regions" turns the song structure of the selected set into regions. It appears only where the set already holds a song structure or something installed can find one.
- [B] Without stems the page shows an empty state with the allowed actions "Split" and "Import".
- [V] Splitting and creating regions show their progress; failure is reported in words. Deleting a set, and importing while sets exist, ask for confirmation first; the text says what is replaced or removed and what stays.
- [V] A set from a package that names no model is called "Imported".
- [V] Mobile: lane controls (name, volume, S, M) above each waveform; S and M keep 48 px targets.

## 6. Waveform – component contract

This section is normative for the implementation. The player is not a DAW; the waveform serves navigation and marker work.

### 6.1 Layers, top to bottom [B]

1. **Timeline/ruler:** time values and position.
2. **Label layer:** point markers **above** the waveform, with marker line and name chip. No end handle.
3. **Waveform layer:** amplitudes stay fully visible; no opaque region areas.
4. **Playhead layer:** global playback position, drawn through all relevant layers.
5. **Region lanes:** separate stacked rows below the waveform; each region with start, end and name.
6. **Interaction overlay:** selection handles, precise drag feedback, context menu and optional magnifier, only when needed.

The drawing order must allow collision avoidance: the active playhead is always recognizable; label chips must not permanently hide the ruler [V].

### 6.2 Semantic UI data model [B for the type split, V for fields]

```ts
// View-model contract only, not a backend or persistence rule.
type LabelMarker = {
  kind: 'label';
  id: string;
  title: string;
  positionMs: number;       // >= 0, within the recording
};

type RegionMarker = {
  kind: 'region';
  id: string;
  title: string;
  startMs: number;
  endMs: number;            // > startMs, within the recording
};

type Marker = LabelMarker | RegionMarker;
```

Empty titles at creation are allowed, but the display needs a sensible fallback name [V], for example "Label 3". A label has **no end time**, neither stored nor implied [B].

### 6.3 Overlapping regions and lanes [B]

- Two intervals that overlap in time never share a lane.
- Non-overlapping regions may share a lane.
- Lane height [V]: 36 px plus spacing; not to be read as the hit-area size.
- Keep the lane layout **as stable as possible during a drag**. If a change requires other assignments, reorder only **after** the drag ends.
- Highlight the selected region in orange; other regions in distinguishable, high-contrast secondary tones.
- Only the selected region gets larger end handles. Dragging a handle must not put a covering block over the waveform.
- A region is moved as a whole by dragging its body; its length stays, it stops at the start and end of the recording and snaps by its start, or else by its end (section 6.6). The pointer shows a grabbing hand while it moves.
- Region titles are real actions: tapping starts playback. Editing uses a long press or an explicit edit action in the list [B].
- No fixed limit on the number of regions in the data. Visible lanes may be reduced on mobile [B].

**Layout algorithm [V]:** interval partitioning per recording with stable assignment and the selected region always visible. Touching at a shared end point is **not** an overlap, so intervals are `[start, end)`. The output is deterministic for the same input.

### 6.4 Labels (point in time only) [B]

- A label is a slim marker at `positionMs`, not a range.
- A short text chip carries the name, for example "Entry" or "Break".
- When chip texts collide, group or condense them, for example "+3". Never draw them illegibly on top of each other.
- Tapping a label plays immediately from its position.
- For a group: tapping opens a compact list; tapping the wanted label then plays (**two steps**) [V].
- A long press opens the permitted actions. Renaming changes the title, not the position.

### 6.5 Gestures: priority and collisions

| Context / gesture | Result | Status |
|---|---|---|
| Single tap on free waveform | Set the playhead target position **without starting playback** | [B] |
| Drag **directly on the playhead** | Scrubbing: move the playhead horizontally | [B] |
| Drag in free waveform area | Pan the zoomed section horizontally | [B] |
| Two-finger pinch | Zoom the time axis | [B] |
| Tap a label chip | Play from the label | [B] |
| Tap a region name | Play from the region start | [B] |
| Tap "Region", then drag over the waveform | Create a region; visible start/end preview | [B] |
| Drag a selected region's handle | Adjust start or end | [B] |
| Drag a region's body | Move the region, keeping its length | [B] |
| Long press on label/region | Show context actions | [B] |
| Tap a `+N` marker group | Open the list of contained labels | [V] |
| Snap switch | Snap to markers on/off | [B] |
| `+` / `−` zoom buttons | Alternative to pinch, usable with mouse and keyboard | [V] |

**Gesture conflicts [V]:**

1. The active "create region" mode takes precedence for drags on free waveform; afterwards return to normal navigation.
2. A hit on a region handle beats a hit on the region body; a horizontal drag on the body moves the region, a tap on it plays. A region body without a title must not be confused with scrubbing.
3. A hit on the playhead beats a free background drag.
4. A two-finger pinch beats a one-finger drag as soon as it is clearly recognized.
5. No hidden double-tap gestures for basic functions.
6. If a handle is hard to hit because of close spacing, offer an enlarged drag preview or precision magnifier [B as an option]; never switch the edited marker at random.

### 6.6 Snap and zoom [B/V]

- Snap to marker positions is **optional** and visibly switchable [B].
- [V] Snap first to labels, region starts and region ends; a musical beat grid is out of scope (D-17).
- [V] Snap is temporarily visible while dragging (line plus name/times) and never triggers a dialog.
- [V] The pinch zoom centre lies between the fingers; with `+`/`−` it lies at the visible playhead if in view, otherwise at the viewport centre.
- [V] "Fit whole recording" is its own clearly distinct action.
- [V] Scrolling and zooming change **only the local viewport**, not the shared playback position.

### 6.6a Region form [B]

The region form creates a region from a name, a start and an end time, and edits the same values of an existing region. It is reachable from the transport/marker area and from the context actions of a region, without a long press. Start and end default to the playhead and the end of the visible range [V]; invalid input (end not after start, outside the recording) shows a message at the field and is not adopted. A region created this way is selected afterwards, like one created by dragging.

### 6.7 Marker list [B]

- One shared list for **labels and regions**, sorted chronologically by start or point time.
- Each row shows type icon, title, time position or start–end, and a directly reachable play action.
- Edit/rename/delete are visible only with the matching capabilities.
- [V] Filter "All | Labels | Regions"; ties in the chronological order are broken stably by type and id.
- Opening a region from the list makes it visible in the waveform without changing the global position merely by highlighting it [V].
- The marker panel offers the **exchange menu** (section 9.5) with "Export" for the selected recording and "Import" [V]. Import appears only with the right to edit labels and regions.
- [V] "Edit" and the exchange menu stand together in the panel's header row; a narrow panel moves them below the title.
- [B] "Edit" is a toggle that shows a tick box on every row, for labels and regions alike; pressed again it hides them and keeps the ticks. [V] It keeps its label and size in both states and is filled while on, so that the header does not move. While ticking, a row shows the tick box in place of its play button and a tap on the row ticks it; name and time keep one line each (a long name is shortened with an ellipsis), so a row stays two lines high in a narrow panel.
- [B] Below the list a footer of icon buttons with tooltips: **+** ("Create region", opens the region form of section 6.6a) and **−** ("Delete selection", disabled while nothing is ticked), with the number ticked. With two or more ticked, **+** turns into the combine icon "New region from selection": a region from the earliest start to the latest end of the ticked markers, named by their titles joined with " + ". "Delete selection" asks once for all ticked markers and names their number.
- [V] A region row's icon carries the colour of its term (section 3.1).

## 7. Shared state and feedback

### 7.1 Shared versus local state [V]

| Shared / authoritative for all clients | Local per client |
|---|---|
| Selected recording | Waveform zoom and visible time range |
| Playback state (play/pause/stop) | Open panel / bottom sheet; the player's Playback / Mix tab |
| Playhead / playback position | Library search and filter input |
| Play mode | Hover, local focus, scroll position |
| Tempo, pitch and volume settings; stem mix; Original / Mix | Current selection / drag preview of a marker |
| Stored labels and regions | Provisional text editing until it is committed |

When another person changes the global position, the visible playback display follows the shared state [B]. A local zoom is not reset by this [V].

### 7.2 Showing remote actions [B]

- Short and non-blocking: "Ben moved the position to 01:12".
- No modal confirmation and no lasting disturbance.
- The playhead and the transport state update visibly.
- [V] If the actor is unknown: "Playback position was changed" rather than an invented name.
- [V] During a local drag, remote updates must not make the handle jump incomprehensibly. Simultaneous editing of one marker follows D-19.

### 7.3 Connection status [B]

| State | Display | Action |
|---|---|---|
| Connected | Subtle signal / "Connected" | none |
| Connecting | "Connecting …" / activity indicator | no pretended live state |
| Reconnecting | "Restoring connection …" | visible, non-blocking where possible |
| Disconnected | Conspicuous but calm notice "Connection to the server lost" | "Reconnect" |
| After reconnect | Align the display with the current shared state | never keep showing a stale position silently |

While disconnected, the UI warns that nothing is processed until the server is connected again, and values changed locally are reset to the shared state (D-22).

[B] The desktop application carries its server and is always connected to it, so its top bar shows the state of its **network server** instead: "Server running" (success colour), "Server off" or "Server trouble". A click on "Server running" shows the addresses as QR codes (section 9.8); otherwise a short dialog says why the server is off and where it is switched on.

## 8. Library

### 8.1 Content [B]

The library is a large, searchable song list. Each recording shows at least its **title**, available metadata and analysed values (**tuning, key, bpm**) where known, and an understandable analysis state. Searching and sorting are central tasks. A recording must be quickly reachable in the player.

### 8.2 Desktop layout [V]

```text
┌──────────────────────────────────────────────────────────────────────┐
│ Logo  Player  Stems  Library               v1.2.0  ● Connected       │
│ Transport bar (section 4.4)                                          │
│ Library                               [⊕ Import recordings]* [⇅ ▾]   │
│ [Search: title, metadata …] [Sort ▾]                                 │
│ [All] [Analysed] [Analysing] [Key ▾] [Tempo ▾]                       │
├──────────────────────────────────────────┬───────────────────────────┤
│ Recording       Length  Hz  Key  bpm     │ Selected recording        │
│ ▶ Back to …     03:00  440  E maj 120    │ Waveform thumbnail        │
│ ▶ Tight Verse   01:45  440  D maj 124    │ Details / tags / version  │
│ ◌ New Groove    —     Analysis: 64 %     │ [Open in player]          │
│                                          │ [Open in stems]           │
│                                          │ [Play] [Edit]** [Delete]**│
└──────────────────────────────────────────┴───────────────────────────┘
* Only where uploading is permitted; "Upload recordings" in a browser, "Import recordings" in the desktop application, an icon button with tooltip where the list is narrow.
** Only where managing is permitted.   ⇅ The exchange menu (section 9.5).
```

With two or more recordings chosen, the selection panel (section 8.5) takes the place of the details.

[V] A recording's row shows the number of its markers (labels and regions) as a small badge where it has any.

### 8.3 Mobile layout [V]

- Search field at the top; sort and filter as reachable touch targets.
- Recordings as readable rows/cards with title, length, key and bpm.
- The primary play action without a long sub-menu.
- Analysis progress directly on the affected recording.
- A detail view instead of the permanent desktop side panel, with the same actions.
- No table columns that force tiny text.

### 8.4 Library actions

| Action | Expectation | Status |
|---|---|---|
| Search | Directly findable, clear search text | [B] |
| Sort | Understandable current sort order | [B] |
| Filter by analysis state | UI proposal for faster searching; no filters by key or tempo | [V] |
| Open a recording | "Open in player" and "Open in stems" load it and switch to that page; clearly distinct from "play now". "Open in stems" is offered with and without stems | [B/V] |
| Play now | Loads and plays the recording; the library stays open. A double click on a row does the same, as a shortcut beside the play action | [V] |
| Marker count | Each row shows how many labels and regions the recording has, updated when they change | [V] |
| Waveform in the details | A picture of the recording shown in the details; it takes no input, because that recording need not be the loaded one | [B] |
| Running analysis | Progress/status per recording, not only a global spinner | [B] |
| Failed analysis | Understandable error message, no invented bpm/key values | [V] |
| Upload / import | "Upload recordings" (browser) or "Import recordings" (desktop application), right-aligned in the title row above the search, the exchange menu to its right; progress and errors shown below the search | [B] |
| Metadata / rename | Only where permitted (section 4.3) | [B] |
| Delete | Confirm; name the recording being deleted | [B] |
| Export / import bookmarks | The exchange menu (section 9.5) for the whole library | [V] |
| Choose several recordings | With mouse and keyboard on a computer (section 8.5) | [B] |
| Split several recordings | With one or more models from the selection panel (section 8.5) | [B] |

A recording is playable while its analysis runs (D-20). Until the analysis delivers a waveform, the player shows an empty waveform with a hint that the analysis is still running. The UI always shows the analysis state.

### 8.5 Choosing several recordings and splitting them [B for the behaviour, V for the arrangement]

Several recordings are split, and regions created for them, in one step from the library. Choosing several is meant for a computer with mouse and keyboard; touch keeps the single choice of section 8.3.

- [B] A plain click chooses one recording and shows its details. Ctrl+click (Cmd+click on a Mac) adds or removes one; Shift+click chooses the range from the last clicked recording; both keys together add the range. Ctrl+A (Cmd+A) chooses all listed recordings, Escape none.
- [B] Dragging a frame with the mouse over the list chooses the rows it touches; with Ctrl (Cmd) held it adds to what is chosen. The list scrolls while the pointer stays near its top or bottom edge.
- [B] Only listed recordings count: a search or filter that hides a chosen recording leaves it out of the action.
- [V] Chosen recordings are outlined like the one whose details are shown. With two or more chosen, the **selection panel** takes the place of the details; where the details have no panel of their own, it stands above the list.
- [B] The selection panel names how many recordings are chosen and offers to clear the choice. For those allowed to split (section 4.3), with an analysis program set up, it offers a drop-down of the models the server can split with now, each named with its stems and ticked independently, and "Split" with the number of jobs. Where the server can find the song structure, the drop-down also offers "Create regions", set apart below the models and ticked on its own; ticked alone, the action reads "Create regions" with the number of jobs. Without a usable model it says why, as in section 5.7; "Create regions" stays available.
- [B] "Split" queues one job per recording and model; the jobs run one after another. A model whose stem set a recording has already is skipped for that recording; nothing is replaced. With "Create regions" ticked, each recording also gets one job for its regions, queued behind its splits; it is skipped for a recording that has no stem set with drums, bass and vocals (four or six stems) and gets none in this step. A notice says how many jobs were queued, skipped and refused, and how many recordings got no regions.
- [B] Each recording shows in the list and in its details whether its split waits, runs (with progress) or has failed, in words; while no split is shown, the same for creating its regions.

```text
┌──────────────────────────────────────────┬───────────────────────────┐
│ ▶ Back to …      (chosen)                │ ☑ 3 recordings selected ✕ │
│ ▶ Tight Verse    (chosen) Splitting 34 % │ [2 models + regions ▾]    │
│ ▶ New Groove     (chosen)                │ [Split (9 jobs)]          │
│ ▶ Late Night                             │ One job per recording …   │
└──────────────────────────────────────────┴───────────────────────────┘
```

## 9. Sign-in and administration

### 9.1 Sign-in / first start [B]

- Normal login with **user name and password**.
- Show guest access only when the admin has enabled it.
- On an instance that is not set up yet, show a separate "Set up first admin" flow, not mixed with the normal login.
- Errors short and understandable; never show passwords in clear text permanently.

### 9.2 Upload [B]

- Visible progress per upload, file name and an unambiguous status.
- An understandable error message and, where sensible, a retry action.
- The analysis step is its own state; "upload succeeded" does not mean "analysis finished".

### 9.3 Managing recordings [B]

Rename, edit metadata, delete with confirmation. The confirmation names the **recording's title** and offers a clearly destructive action.

### 9.4 User administration [B]

Create users, change role, change password, deactivate, delete; switch guest access and the strict password rules on and off. Visible to the admin only, as the tab **"Users"** of the settings (section 9.8); the account menu has no entry for it. [V] Critical changes get a confirmation or a clearly visible success/error message; ordinary field changes need no extra confirmation.

[V] The list uses the body size and weight for names, roles and switches; only the tab and the dialogs have titles. **"New user"** below the list opens a small dialog with user name, password, its repeat and role, "Cancel" and "Create"; it closes once the user exists, and a refusal of the server stays in it above the fields.

[V] The password dialog for another user and the field for a first password ask for the new password **twice** and offer a show/hide toggle; the success notice says that the user is signed out everywhere. A person changes their **own** password in the dialog of section 9.7, not here.

### 9.5 Bookmark exchange [B for the behaviour, V for the arrangement]

Labels and regions can be taken out of the app as a file and brought back, for example to work them out with a spreadsheet or an LLM. The **exchange menu** has the two actions "Export" and "Import"; it sits in the marker panel (section 6.7) and in the library's toolbar (section 8.4). It is a menu or button, not a screen of its own, and not part of the navigation.

**Export** [B]
- The person chooses the format, **JSON** (labels and regions with ids and versions, the details of the recording) or **CSV** (one row per label or region, for spreadsheets).
- From the marker panel the export covers the **selected recording**; from the library it covers **all recordings** [V].
- The device saves a file named after the recording (`<title>.bookmarks.json` or `.csv`) or, for the library, `veltrunox-bookmarks.json` or `.csv` [V]. A failure is reported in words (section 10); there is no half-written file.
- Every signed-in person and guest may export.

**Import** [B]
- The person chooses a `.json` or `.csv` file on the device. The file decides which recordings are affected, wherever the import was started; the dialog says so.
- Nothing is written before the person has seen the **import preview** and confirmed. The preview is a dialog (`ImportPreviewDialog`) with one row per recording of the file:
  - the title of the recording (or its id if the server does not know it), and a status: **ready**, **conflict** (an entry carries the id and version of a bookmark that was changed or deleted meanwhile), **invalid** (entries the server refuses) or **unknown recording**;
  - for a ready recording the numbers of **new**, **changed**, **unchanged** and **removed** bookmarks;
  - for every other status the issues, each with its place in the file ("Label 3", "Region 1") and a reason in words, in the language of the interface.
- An import **replaces all labels and regions** of a recording it lists. The number of **removed** bookmarks is therefore always visible before confirming and is highlighted when above zero [B].
- Actions: "Apply" (available when at least one recording is ready) and "Cancel". Recordings that are not ready are left as they are, also after "Apply"; the dialog says so. If conflicts exist, an option "Also overwrite entries that were changed meanwhile" is offered, off by default [V]; switching it on refreshes the preview.
- After applying, a notice states how many recordings were updated and how many were left as they were [V]; the bookmarks everywhere (list, waveform, other clients) update through the shared state as after any other edit.
- A file that cannot be read at all (not JSON, a CSV with a wrong column, an unsupported format version) shows one understandable error and no preview.
- Import is hidden without the right to edit labels and regions (section 4.3).

### 9.6 API tokens [B for the behaviour, V for the arrangement]

An API token lets a script or an LLM read and, if allowed, edit bookmarks without a password. It is made and managed by the signed-in person for themselves, in a dialog opened from the account menu; it is not part of the navigation. A guest has no account and no such entry.

- The dialog lists the person's tokens with name, reach ("Read only", "Read and edit bookmarks" or "Library sync"), creation date and last use ("never" until used). The token text is never listed. "Library sync" tokens are made by the pairing of section 9.9 and named after the server that paired; revoking one makes that server ask to pair again.
- **Make:** a name and the reach ("Read only" or "Read and edit bookmarks"; "Library sync" is not offered here); after confirming, the dialog shows the **token text once**, with a "Copy" action and the plain statement that it cannot be shown again. Closing the notice removes the text from the screen.
- **Revoke:** with a confirmation that names the token; afterwards the token no longer works.
- A token reaches at most what its owner may do and never more than reading and editing bookmarks, except the reach **"Library sync"**, which lets another server read and write the library (recordings, bookmarks, settings, stem sets) for the sync of section 9.9; it never reaches users or models. The dialog says what each reach allows next to the choice.
- The token text is not written to logs, the address bar or local storage.

### 9.7 Change own password [B for the behaviour, V for the arrangement]

Every signed-in account, admin or not, can change its own password. The dialog opens from the account menu, between "API tokens" and "Sign out"; it is not part of the navigation. A guest has no account and no such entry.

- **Fields:** "Current password", "New password" and "Repeat new password", each with a show/hide toggle. Below the new password the rule of the active password policy is shown (section 9.4 and the sign-in forms use the same wording).
- **Current password is required**, so that an unattended signed-in device cannot take over the account. An admin changing another person's password (section 9.4) does not need it.
- **Validation:** an empty field, a new password that breaks the policy and a repeat that differs are reported at the field they concern before anything is sent. A wrong current password and any other refusal by the server are reported in words **inside the dialog**, at the current-password field where it applies; the dialog stays open and keeps the new password.
- **Before confirming** the dialog states that the person is signed out everywhere, on this device too, and signs in again with the new password.
- **After success** the person is signed out [V] (D-27) and lands on the sign-in screen, which says that the password was changed. API tokens keep working.
- Passwords are never shown permanently, written to logs, the address bar or local storage.

### 9.8 Models of the analysis [B for the behaviour, V for the arrangement]

Splitting needs a model, which is not part of the application. The admin downloads and deletes models in the **settings**, a view opened by the gear in the top bar; it is not part of the navigation.

**Settings** [B for the content, V for the arrangement]: one tab per section this person has, each with icon and name, also when there is only one, in this order; the gear appears only where there is a tab to show.

| Tab | Content | Who |
|---|---|---|
| Server | the network server of the desktop application; its addresses, each of which opens a **QR code** with the Veltrunox turtle in its middle (highest error correction, dark on white with a quiet zone), with "Copy address" and, for several addresses, paging; while no user exists and guest access is off, the refusal leads to the tab "Users" | desktop application |
| Users | section 9.4 | admin, local owner |
| Sync | the known servers of section 9.9 | as in section 9.9 |
| Analysis | "Graphics card" above "Models" | as below |
| Regions | the region colour list (section 3.1): per term a colour dot that opens a colour choice (preset swatches and a hex value), the term, move up, move down and remove; "Add term", "Discard" and "Save"; nothing is stored before "Save"; empty and repeated terms (case ignored) are refused at their field; at most 64 terms of at most 40 characters | those allowed to manage recordings |

A long tab scrolls inside the dialog; the tabs and the title stay. The models are the part "Models" of the tab "Analysis". In the desktop application the local owner has it. Others have none, and neither has anybody on a server on which no model can be downloaded.

- One row per model with its name and stems, its size, the source it is downloaded from, its terms of use and its state: **not installed**, **downloading**, **installed** or **failed**.
- **Download:** a confirmation first, which names the model, the size, the source and the terms in words and says that observing the terms is the operator's matter. Nothing is downloaded before the confirmation.
- A running download shows its progress and offers **Cancel**. It goes on when the dialog is closed. A cancelled or failed download leaves nothing behind; a failure is reported in words and can be tried again.
- **Delete:** with a confirmation that names the model. Stems split with it stay. While a splitting job needs the model, deleting is refused with the reason.
- Installing or deleting a model changes what "Split" offers (section 5.7) without a restart.
- **Graphics card:** where the server's machine has an NVIDIA card the analysis could use (Windows and Linux), the tab "Analysis" has a part "Graphics card" above "Models": a switch that says whether Demucs runs on the card, and below it the NVIDIA libraries as one download with size, source, terms, state and the same actions and confirmations as a model. While the libraries are missing the switch is off, cannot be used and says to download them. The switch applies to everybody and from the next job on.

### 9.9 Library sync [B for the behaviour, V for the arrangement]

German texts call it "Synchronisation" (verb "synchronisieren").

Two servers, for example the desktop application on a computer and the server on a Raspberry Pi, can bring their libraries to the same state: recordings, labels and regions, playback settings and stem sets (not users, tokens or settings). The headless server is the library the desktop applications return to; it never starts a sync. The local owner of the desktop application sets up peers in the tab **"Sync"** of the settings (section 9.8) and starts syncs from the **sync menu** in the top bar; neither is part of the navigation. The desktop application is the one that starts the sync; the other server is the **peer**.

**On every server** [B]
- The settings of a headless server (admin) and of the desktop application (local owner) show a list **"Servers that have synced with this one"** with name and time of the last sync of each, with "Forget" and a confirmation that says that forgetting lets a server that comes back later re-add what was deleted meanwhile. A headless server offers nothing else for the sync.
- A switch **"Visible on the network"** (on by default) says whether the server announces itself on the local network while its network endpoint is on. Next to it the settings show the **fingerprint** of the server's certificate authority (SHA-256, in groups), so that a person pairing with it can compare it; the server writes it to its log at start as well.

**Peers** (desktop application) [B]
- The tab "Sync" of the settings lists the known peers: name, address and the time of the last sync of each, with **"Remove"**. It does not check them, add, pair or sync; all of that is in the sync menu. A peer paired over plain HTTP carries a visible mark "unencrypted".
- The sync menu checks each peer as it opens and shows its state: **ready**, **not reachable**, **pair again** (token revoked or refused), **peer too old** (no sync support), **certificate changed** and **name does not match the certificate**.
- **Add server**, at the end of the sync menu, opens the pairing dialog (`PairDialog`), one step at a time:
  1. **Find:** "Search" lists the servers found on the local network (`DiscoveredServerList`) by name and address, without this one and without peers already paired; the list is refreshed on request and old entries disappear. An address can be typed instead, for another network or where nothing is found. Being found means nothing about trust.
  2. **Trust:** the dialog checks the server and says what it found: trusted by the system (nothing to do), **not trusted** with the name of its certificate authority and its fingerprint to compare with the one the server shows in its settings (`FingerprintCheck`, "Trust this server" / "Cancel"), or **unencrypted** with a plain warning that the password and the whole library travel readable on the network and a deliberate confirmation (a checkbox and a separate button). A wrong name in the address and an untrusted authority are named apart, each with what to do.
  3. **Sign in:** user name and password of an admin of the peer. The dialog makes the sync token itself and keeps only the token; a refused password and an account that is not an admin are named apart. The password is not kept, not shown again and not written to logs, the address bar or local storage.
- **Remove** asks for confirmation and forgets the peer and the state kept for it. Libraries stay as they are; the next sync with it starts as a first sync. The token on the peer stays until it is revoked there; the confirmation says so.
- **Certificate changed**: the peer cannot be used until the person has compared and accepted the new authority, with a warning that a changed authority may also mean a different server.
- **Pair again** repeats the sign-in step for that peer; its sync state is kept.

**Sync menu** [B]
- In the desktop application, for those allowed to sync, an icon button "Sync" in the top bar opens a menu of the peers, each with its state, checked as the menu opens, and "Add server". A ready peer starts the comparison; one to **pair again** opens the sign-in for it and one whose **certificate changed** opens the comparison of its fingerprint, each named in its entry; any other state cannot be chosen. Without peers the menu says so.
- While a sync runs or waits in its preview, the button opens its dialog instead of the menu. The report of an ended sync is not shown again by the button.

**Compare** [B]
- Choosing a peer reads both libraries and opens the **sync preview** (`SyncPreviewDialog`); nothing is written before the person has seen it and confirmed. The preview has one row per recording that differs (`SyncOutcomeRow`) with its title and a status: **to the peer**, **from the peer**, **both directions**, **removed here**, **removed on the peer**, **conflict**, **differs, not synced** (stem sets of one model that differ) and **error**. Recordings without a difference are counted, not listed.
- A row gives the numbers of added, changed and removed labels and regions, whether settings or stem sets change and the amount of data to send and receive. A recording that is to be created or removed on a side says so in words.
- **Removals** are highlighted and counted at the top ("2 recordings are removed on the peer, 1 here"); a removal is never part of a preview without being visible [B].
- **Conflicts**: where both sides changed the same label, region or setting, the row shows both values with their change times and a choice **"Keep this server's" / "Keep the peer's"**. The side with the later change is preselected. A conflict whose times lie too close to be decided is marked **"Undecided"** and has no preselection; "Apply" is disabled until each undecided conflict has a choice, or the person chooses "Leave undecided conflicts as they are" [B].
- If the clocks of the two servers differ by more than a minute, a notice says so and that the preselections may be wrong [B]. If the peer is not reachable or too old, the preview shows one understandable error and nothing else.
- The first sync with a peer never removes anything; the preview says so [B].
- Actions: "Apply" (when at least one row can be applied) and "Cancel".

**Apply** [B]
- A progress view (`ActivityStatus`) names the recording being synced and shows overall progress by recording and data. "Cancel" stops after the recording in progress; the library is then consistent, and the report says what was left. The dialog can be closed while the sync goes on; the sync menu and the peer's row show the run.
- The **report** lists the outcome per recording, the conflicts and how they were decided, and the errors, each with a reason in words. A recording that changed meanwhile on a side is reported as changed meanwhile and left for the next sync, not overwritten.
- Other clients of both servers see the results through the shared state as after any other edit. A recording that is being played and is removed by the sync stops, as after a deletion (section 9.3).
- Only one sync runs at a time on a server, with one peer; a second start says so.

Texts are German and English like the rest of the interface (D-21).

## 10. System states and errors

Common vocabulary in the player and the library [B]:

| State | Element | Example text | Expected behaviour |
|---|---|---|---|
| Empty | icon + explanation + next action | "No recording selected yet." | "Select a recording" |
| Loading | progress or spinner | "Loading recording …" | no unclear, seemingly usable waveform |
| Error | error icon + text + action | "The recording could not be loaded." | "Try again" |
| Disconnected | offline status + action | "Connection to the server lost." | "Reconnect" |
| Analysing | recording-specific status + progress | "Analysing (64 %)" | do not pretend analysis data yet |

Rules [V]:

- Show real percentages only when the UI receives a progress value; otherwise show indeterminate progress.
- An error text says **what** does not work and, where sensible, **what is possible next**. No bare error codes.
- No full-screen error page for a single faulty recording while the library as a whole stays usable.
- Status icons are not conveyed by colour alone; add meaningful ARIA status messages.

## 11. Component catalogue

| Component | Variants / states | Responsibility |
|---|---|---|
| `AppShell` | mobile/tablet/desktop | navigation, screen frame, global status area |
| `BrandMark` | compact/full | logo without distorted proportions |
| `ActionButton` | primary/secondary/danger; default/pressed/disabled/loading | simple triggering, focus/touch |
| `IconButton` | default/selected/disabled | clearly labelled icon button, accessible name |
| `TextField` | normal/focus/error/readonly | input and error messages |
| `SelectField` | normal/focus/disabled | options, clear current choice |
| `NumericControl` | normal/invalid/disabled | factor/bpm/Hz and limit errors |
| `SliderControl` | normal/dragging/disabled | tempo, volume; no too-small handles |
| `ConnectionStatus` | connected/connecting/reconnecting/disconnected | live connection display (browser and headless server) |
| `ServerIndicator` | running/off/trouble/checking | state of the desktop application's network server; opens the addresses as QR codes |
| `VersionStamp` | version/version and build time | version of the app in the top bar |
| `SettingsDialog` | one tab/several tabs | the settings as tabs |
| `AddressQrDialog` | one address/several addresses | an address as QR code with the turtle, copy, paging |
| `UsersPanel` | loading/listed/error | the tab "Users" |
| `NewUserDialog` | editing/creating/refused | a new user in a small dialog |
| `RegionColorsEditor` | unchanged/changed/invalid/saving | the region colour list with colour choice, order and save |
| `SyncMenuButton` | menu/sync shown | the peers with their state and "Add server", in the top bar of the desktop application |
| `ActivityStatus` | idle/loading/progress/success/error | upload and analysis progress |
| `RecordingListItem` | normal/selected/chosen/analysing/splitting/creating regions/unavailable | title, values, marker count, split or regions state, direct play action and double click |
| `SelectionFrame` | idle/dragging | mouse frame over the list that chooses rows |
| `SelectionPanel` | count only/splittable/no model/queuing | several chosen recordings, models to split with, regions, "Split" |
| `ModelChoiceMenu` | closed/open/disabled | models and "Create regions" ticked independently in a drop-down |
| `RecordingDetails` | read/edit | data and management actions |
| `TransportBar` | no recording/loaded/offline; one row/two rows/mobile | loaded recording and global playback controls on every main page |
| `TransportControls` | stopped/playing/paused | playback control |
| `OverviewWaveform` | ready/loading/empty | whole recording with scrubbable playhead |
| `MixSourceSwitch` | original/mix/mix unavailable | choose original recording or stem mix |
| `PlayerPanelSwitch` | playback/mix, with change marks | local choice of the player's panel |
| `MixStrip` | audible/silent/inactive | one stem: vertical volume, solo, mute |
| `PlayModeToggle` | to end / to region end / loop | three-state play mode |
| `WaveformViewport` | default/panning/zooming | time-axis view and zoom |
| `WaveformRenderer` | ready/loading/empty | amplitudes, no input logic |
| `TimelineRuler` | various zoom levels | time labels |
| `Playhead` | idle/dragging/remote-updated | position and scrubbing |
| `LabelLayer` | normal/clustered/selected | point markers and collisions |
| `RegionLaneLayout` | normal/editing/compact | overlap-free lane arrangement |
| `RegionItem` | normal/selected/ticked/coloured/dragging | region title, colour by term and interaction, moved by its body |
| `RegionHandle` | normal/dragging/precision | start/end handles |
| `MarkerList` | all/labels/regions; editing with ticks | shared chronological list |
| `MarkerListFooter` | nothing ticked/one/several | "Create region" or "New region from selection", "Delete selection" |
| `ContextActions` | label/region, permissions | context actions |
| `ConfirmDialog` | destructive | explicit confirmation of deletion |
| `ExchangeMenu` | closed/open/import hidden | export and import entry in the marker panel and the library |
| `ImportPreviewDialog` | reading/ready/applying/done/error | preview of an import with per-recording outcome and the confirmation |
| `ImportOutcomeRow` | ready/conflict/invalid/unknown | one recording of the preview with counts or issues |
| `TokenDialog` | list/making/secret shown/error | API tokens of the signed-in person |
| `TokenSecretNotice` | shown | the new token text once, with copy action |
| `SyncSection` | no peers/peers/running | the peers with "Remove", "Add server", the servers that synced and "Visible on the network", in the settings |
| `PeerRow` | idle/running | one known peer in the settings with address, last sync, the unencrypted mark and "Remove" |
| `PairDialog` | find/checking/trust/sign in/pairing/error | pairing with a server: find, trust, admin sign-in |
| `DiscoveredServerList` | searching/found/empty | servers found on the local network, and the typed address |
| `FingerprintCheck` | untrusted/changed/unencrypted | name and fingerprint of a certificate authority, or the plain-HTTP warning, with the confirmation |
| `CounterpartsList` | empty/listed | servers that have synced with this one, with "Forget" |
| `NetworkVisibilitySwitch` | on/off | "Visible on the network" with the server's fingerprint |
| `SyncPreviewDialog` | reading/ready/applying/done/error | preview of a sync with removals, conflicts and the confirmation |
| `SyncOutcomeRow` | to peer/from peer/both/removed/conflict/not synced/error | one recording of the preview or report |
| `SyncConflictChoice` | decided/undecided | pick this server's or the peer's value of one conflict |
| `ToastNotice` | info/success/warning/error | non-blocking feedback |
| `StemLane` | audible/silent/inactive | one stem: volume, solo, mute and waveform |
| `StemControls` | normal/disabled | volume, solo and mute of one stem |
| `StemSetPicker` | one/several sets, disabled | choose the selected stem set, delete it |
| `StemSetActions` | empty/ready/analysing/error | split by model, create regions, import, export |

### 11.1 Component contract form [V]

Each implemented component keeps a short contract:

```yaml
name: RegionItem
purpose: Show a named region in exactly one lane and make it directly playable
inputs: [region, selected, effectiveCapabilities, displayGeometry]
outputs: [onPlay(regionId), onSelectForEdit(regionId), onRequestContextMenu(regionId)]
visualStates: [default, selected, dragging, disabledByAvailability]
interaction: 'Tap title = play; long press = actions; end handles only when selected'
accessibility: 'Name, start/end, action and selection state are readable'
```

A contract describes behaviour and presentation only, not server or audio implementation.

## 12. GUI architecture

The structure and quality rules in [`GUI-Architecture.md`](../development/GUI-Architecture.md) apply. In addition [V]:

- Waveform and lane renderers work on **pure, deterministic data** and can be tested in isolation with test data.
- A presentation component does not know a concrete transport or persistence library.
- Shared and local state are separated explicitly (section 7.1).

Data flow:

```text
User action
  → feature intent (e.g. PlayMarker, MovePlayhead, ResizeRegion)
  → controller / use case (not part of the visual component)
  → new shared state or feedback
  → UI projection / view model
  → pure components

Local action (e.g. zoom)
  → local viewport state
  → waveform rendering
  (no change to shared playback)
```

## 13. Accessibility and practical usability [V]

1. Every primary action works by touch **and** keyboard; context actions are not available through a long press only.
2. No central operation requires a pinch; `+`/`−` and "fit view" complement it.
3. Visible keyboard focus on all interactive elements; a sensible focus order.
4. Screen reader: "Entry, 25 seconds, play"; region "Chorus, 40 seconds to 1 minute 32 seconds, play"; native semantics where possible.
5. Time and progress values are not shown as bars only; text is available.
6. Drag alternatives: a region can be created, and start/end of a selected region changed, in the region form with editable time fields.
7. Errors and offline messages use suitable status/alert semantics without stealing focus repeatedly.
8. Stay functional with `prefers-reduced-motion` and enlarged system fonts.
9. With a very dense waveform, avoid uncontrolled hit-area overlap: offer a selection/precision view.

**Touch test:** operation with a thumb, without hover, on a narrow portrait smartphone; test overlapping lanes and densely placed labels explicitly.

## 14. Acceptance criteria for v0.1

Scenarios for UI acceptance tests; test data suffices, no real audio or server integration is needed.

| ID | Test | Expected result |
|---|---|---|
| UI-AC-01 | Tap a label once | Play intent triggered for exactly that position |
| UI-AC-02 | Tap a region name once | Play intent from the correct region start |
| UI-AC-03 | Show three overlapping regions | No overlap inside a lane; titles and end points recognizable |
| UI-AC-04 | Enlarge a region by its handle | Only the active region has large handles; no lane jump mid-drag |
| UI-AC-05 | Tap "Set label here" | Label created exactly at the current position; editable later |
| UI-AC-06 | Tap free waveform | Playhead target set, **no** unwanted playback |
| UI-AC-07 | One-finger drag, free vs. on the playhead | Free: pan; playhead: scrub; clearly distinct |
| UI-AC-08 | Choose "Region", drag over the waveform | New interval created in at most two steps |
| UI-AC-21 | Create a region in the region form | Name, start and end are validated (end after start, within the recording); the region appears in its lane and in the marker list |
| UI-AC-09 | More than two region lanes on a narrow phone | Two lanes visible by default; "All regions" reachable |
| UI-AC-10 | Many nearby labels | Labels not illegibly overlapping; groups playable in at most two taps |
| UI-AC-11 | Simulate an external position change | Playhead updates; non-blocking notice about actor/position |
| UI-AC-12 | Cut the connection | Clear status and "Reconnect"; no misleading live display |
| UI-AC-13 | Analysis running for a recording | Unambiguous progress/status on that recording; missing values not invented |
| UI-AC-14 | User without management rights | No visible delete or management actions |
| UI-AC-15 | Enter a target bpm outside the 0.5×–2× factor | Visible limit notice, no silent adoption |
| UI-AC-16 | Operate primary functions by keyboard | Play, pause, marker selection, zoom alternatives reachable |
| UI-AC-17 | Switch responsively from desktop to phone | Waveform and transport keep priority; no shrunken desktop table |
| UI-AC-18 | Delete a recording (admin) | Confirmation with the concrete title and a destructive action |
| UI-AC-19 | Cycle the play mode and play a region | "To end" continues after the region end; "to region end" stops there; "loop" repeats |
| UI-AC-20 | Change the volume on one client | All clients show the new value without reloading |
| UI-AC-22 | Export the bookmarks of the selected recording as JSON and as CSV | A file with the expected name is saved; it holds every label and region, in JSON with id and version |
| UI-AC-23 | Choose an import file | The preview appears first; no bookmark changes before "Apply" |
| UI-AC-24 | Import a file with one recording that is ready, one in conflict, one invalid and one unknown | Four rows with their status; issues name the place and a reason in words; "Apply" changes only the ready recording |
| UI-AC-25 | Import a file that leaves out stored bookmarks | The removed count is visible and highlighted before "Apply" |
| UI-AC-26 | Switch on "Also overwrite entries that were changed meanwhile" in a preview with a conflict | The preview is refreshed; the formerly conflicting recording is ready |
| UI-AC-27 | Open the exchange menu without the right to edit labels and regions | "Export" is there, "Import" is not |
| UI-AC-28 | Make an API token | The token text is shown once with "Copy"; the list afterwards shows name, reach and last use but not the text |
| UI-AC-29 | Revoke an API token | A confirmation names the token; afterwards it is gone from the list |
| UI-AC-30 | Open the account menu as a guest | No entry for API tokens |
| UI-AC-31 | Open the account menu as a user, as an admin and as a guest | User and admin see "Change password"; the guest does not |
| UI-AC-32 | Submit the password dialog with an empty field, a new password that breaks the policy, or a differing repeat | The problem is named at its field; nothing is sent |
| UI-AC-33 | Enter a wrong current password | A message in the dialog names the current-password field; the dialog stays open |
| UI-AC-34 | Change the own password successfully | The person is signed out and sees the sign-in screen with the note; the new password signs in, the old one does not |
| UI-AC-35 | Open the Stems page for a recording with stems | One lane per stem with volume, solo and mute; one playhead through all lanes |
| UI-AC-36 | Solo and mute stems; switch to "Original" | Silent lanes and strips are marked in words; with "Original", they are inactive |
| UI-AC-37 | Open the Stems page without stems as a user without management rights | An empty state, no "Split" or "Import" |
| UI-AC-38 | Split a recording that already has stems with another model | Both sets are kept, the new one is selected, the used models are disabled under "Split" |
| UI-AC-39 | Choose another stem set, then delete it | The page shows the chosen set with a reset mix; deleting asks first and another set is shown |
| UI-AC-40 | Change between Player, Stems and Library during playback | The transport bar stays in the same place and keeps working |
| UI-AC-41 | No recording is loaded | Only the library can be chosen; the bar says so and its playback controls are disabled |
| UI-AC-42 | Drag in the overview waveform | The shared position follows on all clients |
| UI-AC-43 | Look at a recording without stems in the bar | "Mix" is disabled with the reason; "Original" is marked |
| UI-AC-44 | Switch the player between "Playback" and "Mix" on one client | The waveform does not move; other clients keep their tab; fader changes appear on all |
| UI-AC-45 | "Open in stems" and "Play" in the library | The first loads the recording and shows the Stems page; the second plays and stays in the library |
| UI-AC-46 | Narrow the window below 1200 px and to phone width | The waveform moves to a second row; on the phone the bar sits above the bottom navigation |
| UI-AC-47 | Choose recordings with Ctrl/Cmd+click, Shift+click, Ctrl/Cmd+A and a dragged frame, with and without Ctrl/Cmd | The chosen ones are outlined; from two on the selection panel names their number; Escape clears it |
| UI-AC-48 | Tick two models for three recordings, one of which has stems of one model, and split | Five jobs are queued and one skipped; the notice says so; nothing is replaced |
| UI-AC-49 | Look at the library while jobs wait and run | Each affected recording shows its split waiting or running with progress; a failure is named in words |
| UI-AC-50 | Tick one model and "Create regions" for three recordings, one of which has only a vocals set, and run it | Each recording gets its split; regions are queued behind it for all three; with "Create regions" alone, the recording with only vocals is skipped and the notice counts it |
| UI-AC-51 | Open the settings of a headless server as a user, as a guest and as an admin, and of the desktop application | On the headless server only the admin sees the servers that have synced with it and "Visible on the network", and nobody can add a peer or start a sync; the desktop application shows the tab "Sync" and the sync menu in the top bar |
| UI-AC-52 | Pair with a wrong address, a wrong password, a non-admin account and a valid admin account | The first three name the problem in words and save nothing; the fourth saves the peer as "ready"; no token or password is shown or asked for again |
| UI-AC-61 | "Search" with a server on the local network | The server appears by name and address; this server and peers already paired do not; typing an address works without a search |
| UI-AC-62 | Pair with a server whose certificate authority is not trusted, and with one over plain HTTP | The first shows the authority's name and the same fingerprint as the server's settings and needs "Trust this server"; the second needs the deliberate confirmation, and the peer is marked "unencrypted" |
| UI-AC-63 | Address with a name the certificate does not carry; a paired peer whose authority changed | The first says that the name does not match the certificate, distinct from an untrusted authority; the second shows "certificate changed" and cannot be compared until accepted again |
| UI-AC-64 | Revoke the sync token on the peer, then compare | The peer shows "pair again"; signing in again restores it without losing its sync state |
| UI-AC-65 | Two peers; compare with the first, then start the second during the run | The second start says that a sync is running; after the first ends, the second runs |
| UI-AC-53 | Press "Compare" for two libraries that differ | A preview with one row per differing recording; nothing changes before "Apply" |
| UI-AC-54 | Compare when recordings would be removed | The removals are counted and highlighted at the top and in their rows |
| UI-AC-55 | Compare right after setting up a peer | The preview says that the first sync removes nothing, and no row removes anything |
| UI-AC-56 | A conflict with a clearly later change, and one with changes too close to decide | The first has the later side preselected, the second none; "Apply" stays disabled until the second has a choice or is left as it is |
| UI-AC-57 | Compare with clocks that differ by more than a minute | A notice names the difference |
| UI-AC-58 | Cancel during "Apply" | The sync stops after the current recording; the report names what was left |
| UI-AC-59 | Compare when the peer cannot be reached or is too old | One error in words and no preview |
| UI-AC-60 | Compare when two stem sets of one model differ | The row says "differs, not synced"; both sets stay |

These are target criteria, not statements about existing code.

## 15. Decisions and open points

### 15.1 Confirmed design decisions [B]

- **D-01:** dark, logo-inspired surface with teal/cyan and orange.
- **D-02:** touch-first, high contrast, large targets, responsive layouts.
- **D-03:** labels = points in time; regions = time intervals.
- **D-04:** label chips above a freely visible waveform.
- **D-05:** overlapping regions in separate lanes; non-overlapping ones may share a lane.
- **D-06:** only the active region has large handles; lanes stay stable during a drag.
- **D-07:** a tap on a label or region title starts playback; a long press opens permitted actions.
- **D-08:** a label at the current position in one action; a region in two steps.
- **D-09:** on mobile at most two region lanes at first; the rest expandable; dense labels grouped.
- **D-10:** one shared chronological marker list.
- **D-11:** server-based shared playback and unobtrusive display of others' position changes.
- **D-12:** missing rights mean hidden actions.
- **D-13:** the library is a large song list; no setlists; no admin area in the navigation; administration lives in the tabs of the settings.
- **D-14:** rights follow the product's role model (section 4.3).
- **D-15:** play mode is a three-state toggle next to the play button: play to end (always the initial state), play to region end, loop; it only affects region playback.
- **D-16:** connected clients are shown as a count only, not by name.
- **D-17:** no musical grid (bars/beats) and no beat snap.
- **D-18:** no separate bpm per region. Tempo detection per region may follow later.
- **D-19:** simultaneous editing of one marker: the server is authoritative and the last write wins. A local drag is not interrupted; when it ends, the shared state is shown, and if another client's change replaced it, a short notice says so.
- **D-20:** a recording is playable during analysis; until the waveform exists the player shows an empty waveform with a hint that the analysis is running.
- **D-21:** the first version supports German and English; strings come from a catalogue.
- **D-22:** while the server is not connected, the UI warns that nothing is processed; locally changed values are reset to the shared state.
- **D-23:** no stored view preferences; zoom and scroll are local and temporary.
- **D-24:** a new label is named "Label N" (N = number of labels plus one) without a name prompt; the name is editable afterwards. The same applies to regions ("Region N").
- **D-25:** bookmarks leave and enter the app as files (JSON and CSV); an import replaces all labels and regions of each recording it lists and always goes through a preview that shows what is added, changed and removed (section 9.5).
- **D-26:** API tokens are made, listed and revoked in a dialog of the account menu; the token text is shown exactly once (section 9.6).
- **D-27:** every account changes its own password in a dialog of the account menu, with its current password; afterwards the person is signed out everywhere, this device included, and signs in with the new password (section 9.7).

- **D-28:** a recording with stems has a Stems page next to the player with one waveform lane per stem (volume, solo, mute, one playhead); each model's stem set is kept and one is selected; the mix is shared and stored with the recording (section 5.7).
- **D-29:** one transport bar on Player, Stems and Library shows the loaded recording with transport, a scrubbable overview waveform, "Original | Mix" and volume; on wide screens in one row (section 4.4).
- **D-30:** the player's panel below the waveform switches between "Playback" (tempo, pitch) and "Mix" (vertical stem faders), which set the same mix as the lanes of the Stems page (section 5.1).
- **D-31:** the library opens a recording in the player or on the Stems page; its waveform in the details is a picture only (section 8.4).
- **D-32:** on a computer several recordings are chosen in the library with mouse and keyboard and split with several models in one step; one job per recording and model, existing stem sets are kept; regions can be created in the same step, behind the splits (section 8.5).
- **D-33:** the desktop application syncs its library with any number of peers, one at a time, started by hand from the sync menu in the top bar and set up in the settings, always through a preview that shows removals and conflicts before anything is written; the first sync removes nothing. A headless server never starts a sync (section 9.9).
- **D-34:** a conflict has a preselected side by the later change; where the clocks cannot decide it, the person must choose or leave it as it is; stem sets of one model that differ are not synced.
- **D-35:** a peer is added by finding it on the network or typing its address, comparing the fingerprint of its certificate authority where the system does not trust it, and signing in once with an admin account of the peer; nobody copies a token or a certificate. Plain HTTP needs a deliberate confirmation and stays marked (section 9.9).
- **D-36:** regions are coloured by the start of their name from one list of terms and colours on the server, which those allowed to manage recordings edit in the settings (section 3.1).
- **D-37:** the settings are tabs; user administration is one of them, not an entry of the account menu (sections 9.4, 9.8).

### 15.2 Proposals to validate [V]

- **V-01:** hex values, type scale, spacing and breakpoints (section 3).
- **V-02:** mobile/desktop navigation patterns and library filters.
- **V-03:** marker clusters `+N` with a selection list and the fixed two-step rule.
- **V-04:** precise gesture priority, half-open intervals `[start,end)` for the lane layout, local viewport.
- **V-05:** component model, interaction intents and module boundaries.
- **V-06:** accessibility and UI test criteria (sections 13 and 14).

### 15.3 Open decisions [O]

None at present.


## 16. Implementation order

Two isolated layers, first without server and audio:

1. Foundations from `design-tokens.json` and the visual base components (button, slider, input, status, modal) with all states.
2. `WaveformViewport` and `RegionLaneLayout` with deterministic test data: three overlapping regions, two labels, one marker group, region creation, handles, pan/zoom/scrub, direct play intent.
3. Compose the library and the player from the same components.
4. Responsive, contrast and touch tests against UI-AC-01 to UI-AC-34 and UI-AC-40 to UI-AC-50.
5. Bookmark exchange (section 9.5) and API tokens (section 9.6) on top of the library and the marker list.
6. Library sync (section 9.9) in the settings and the top bar, after the server side exists.
7. Carry validated numbers and behaviour into the next version; close open points with an explicit decision.
