---
name: Glance — Desktop Companion
screen: Start screen
reference_viewport: 1280 × 1024
theme: light
colors:
  light:
    primary: "#00668A"
    on-primary: "#FFFFFF"
    primary-container: "#38BDF8"
    on-primary-container: "#004965"
    secondary: "#3B6379"
    on-secondary: "#FFFFFF"
    secondary-container: "#BDE5FF"
    on-secondary-container: "#40677E"
    tertiary: "#855300"
    on-tertiary: "#FFFFFF"
    tertiary-container: "#F1A02B"
    on-tertiary-container: "#613B00"
    error: "#BA1A1A"
    on-error: "#FFFFFF"
    error-container: "#FFDAD6"
    on-error-container: "#93000A"
    background: "#F5FAFF"
    on-background: "#171C20"
    surface: "#F5FAFF"
    surface-dim: "#D6DBDF"
    surface-bright: "#F5FAFF"
    surface-container-lowest: "#FFFFFF"
    surface-container-low: "#EFF4F9"
    surface-container: "#EAEEF3"
    surface-container-high: "#E4E9EE"
    surface-container-highest: "#DEE3E8"
    on-surface: "#171C20"
    surface-variant: "#D9E4ED"
    on-surface-variant: "#3E484F"
    outline: "#6E7980"
    outline-variant: "#BDC8D1"
    inverse-surface: "#2C3135"
    inverse-on-surface: "#EDF1F6"
    inverse-primary: "#7BD0FF"
  dark: # defined in the config, not used on this screen
    primary: "#8ED5FF"
    on-primary: "#00354A"
    primary-container: "#38BDF8"
    on-primary-container: "#004965"
    secondary: "#A4CCE6"
    on-secondary: "#023449"
    secondary-container: "#214B61"
    on-secondary-container: "#92BAD4"
    tertiary: "#FFC176"
    on-tertiary: "#472A00"
    tertiary-container: "#F1A02B"
    on-tertiary-container: "#613B00"
    error: "#FFB4AB"
    on-error: "#690005"
    error-container: "#93000A"
    on-error-container: "#FFDAD6"
    background: "#0F1418"
    on-background: "#DEE3E8"
    surface: "#0F1418"
    surface-dim: "#0F1418"
    surface-bright: "#343A3E"
    surface-container-lowest: "#0A0F12"
    surface-container-low: "#171C20"
    surface-container: "#1B2024"
    surface-container-high: "#252B2E"
    surface-container-highest: "#303539"
    on-surface: "#DEE3E8"
    surface-variant: "#3E484F"
    on-surface-variant: "#BDC8D1"
    outline: "#87929A"
    outline-variant: "#3E484F"
    inverse-surface: "#DEE3E8"
    inverse-on-surface: "#2C3135"
    inverse-primary: "#00668A"
  brand:
    accent: "#38BDF8"
    sky-glow: "#7BD0FF"
    sky-mist: "#E3F3FF"
fonts:
  display: "Hubot Sans, sans-serif"
  body: "Commissioner, sans-serif"
  mono: "Reddit Mono, monospace"
  icons: "Material Symbols Outlined"
radius: { sm: 6px, default: 12px, md: 16px, lg: 24px, xl: 32px, full: 9999px }
spacing: { xs: 4px, sm: 8px, md: 16px, lg: 24px, xl: 32px, section: 48px, page-margin: 32px }
---

# Glance Start Screen

## 1. Design intent

A calm desktop welcome screen for a private, on-device, screen-aware voice assistant. It uses a pale sky background, a blue glow rising from the bottom, and frosted "liquid glass" surfaces.

Visual priority:

1. **GLANCE** wordmark
2. Voice palette preview
3. **Set Up Glance** button (the only solid, dark-filled control)
4. Two feature cards
5. Preview link and footer

**Fidelity rule:** reproduce the layout, copy, colors and spacing below as written. Where this file and `code.html` differ, `code.html` wins, except for the fixes in section 10.

## 2. Typography

| Token | Font | Size / line | Weight | Tracking | Used for |
|---|---|---|---|---|---|
| display-lg | Hubot Sans | 84 / 90 | 600 | * | Wordmark (≥768px) |
| display-lg-mobile | Hubot Sans | 32 / 38 | 600 | * | Wordmark (<768px) |
| title-md | Hubot Sans | 16 / 22 | 600 | 0 | Card titles, "Hey Glance", primary button |
| label-lg | Commissioner | 14 / 20 | 500 | 0.01em | Tagline |
| body-md | Commissioner | 14 / 21 | 400 | 0 | Card body, response strip |
| label-md | Commissioner | 12 / 16 | 500 | 0.02em | Card subtitles, preview link, footer |
| label-sm | Commissioner | 12 / 14 | 500 | 0.02em | Listening status, Stop button |
| mono-sm | Reddit Mono | 12 / 16 | 500 | 0 | Keyboard shortcut |

\* The wordmark has a −0.02em token and also the `tracking-tight` class (−0.025em). Check the computed value in the browser if matching to the pixel.

Load these weights from Google Fonts: Hubot Sans 500–700, Commissioner 400–600, Reddit Mono 500, and Material Symbols Outlined (variable weight and fill). Use antialiased text.

## 3. Background

Layers, bottom to top:

**Base gradient** (top to bottom): `#F5FAFF` → `#E3F3FF` at 60% opacity (middle) → `#7BD0FF` at 45% opacity (bottom).

**Glow blobs**, inside the bottom two-thirds of the stage, clipped, `blur(64px)`, no pointer events:

| Size | Color | Position |
|---|---|---|
| 920 × 460 | `#38BDF8` 35% | centered, bottom −128px |
| 560 × 340 | `#7BD0FF` 55% | center at 33% from left, bottom −80px |
| 520 × 320 | `#38BDF8` 40% | right edge at 25% from right, bottom −96px |

Text selection color is `#38BDF8` at 30%.

## 4. Layout

```
┌──────────────────────────────────────────────────────┐
│                      GLANCE                          │
│         Private On-Device Screen Assistant           │
│                                                      │
│ ┌──────────┐  ┌──────────────────────┐ ┌──────────┐  │
│ │ Sees     │  │ orb   waveform   mic │ │ Privacy  │  │
│ │ Screen   │  │ response   shortcut  │ │ card     │  │
│ └──────────┘  └──────────────────────┘ └──────────┘  │
│                  [ Set Up Glance → ]                 │
│               ( Preview Desktop Palette )            │
│                                                      │
│       ( macOS · Windows · Linux | Stop Glance )      │
└──────────────────────────────────────────────────────┘
```

- **Stage:** full width, minimum height 1024px, flex column, footer pinned to the bottom, overflow hidden.
- **Main:** fills the free space, content centered both ways, padding 48px vertical and 32px horizontal.
- **Container:** max width 1152px, vertical gap 32px.
- **Wordmark group:** centered, 4px gap.
- **Grid:** 12 columns, 32px gap, top aligned, 8px top padding. Columns are 3 / 6 / 3.
- **Center column:** pushed down 32px, so the side cards sit higher than the palette. 24px gap between palette and buttons.

Measured positions at 1280 × 1024 (approximate):

| Element | X | Y | Width × height |
|---|---|---|---|
| Left card | 64 | 394 | 264 × 184 |
| Palette | 360 | 426 | 560 × 170 |
| Right card | 952 | 394 | 264 × 163 |
| Primary button | 416 | 620 | 448 × 54 |
| Preview pill | centered | 690 | 198 × 26 |
| Footer pill | centered | 956 | 420 × 44 |

## 5. Surfaces and elevation

All glass surfaces are white with transparency, a white border (1px) and a backdrop blur.

| Surface | Fill | Border | Blur | Shadow | Radius |
|---|---|---|---|---|---|
| Palette | white 60% | white 100% | 40px | 2xl | 32px |
| Feature card | white 65% | white 90% | 40px | lg | 24px |
| Footer pill | white 65% | white 90% | 40px | md | full |
| Mic button | white 85% | white 100% | 24px | sm | full |
| Preview pill | white 70% | white 100% | 24px | sm | full |
| Waveform pill | white 55% | white 80% | none | none | full |
| Response strip | white 50% | `#BDC8D1` 40% | none | none | 16px |

Shadows:

- **sm:** `0 1px 2px rgb(0 0 0 / .05)`
- **md:** `0 4px 6px -1px rgb(0 0 0 / .1), 0 2px 4px -2px rgb(0 0 0 / .1)`
- **lg:** `0 10px 15px -3px rgb(0 0 0 / .1), 0 4px 6px -4px rgb(0 0 0 / .1)`
- **2xl:** `0 25px 50px -12px rgb(0 0 0 / .25)`

## 6. Components

### 6.1 Feature card

- Max width 320px, padding 24px, 8px gap between header and body.
- Header: title and subtitle stacked (4px gap) on the left, 20px icon on the right, vertically centered.
- Title `#171C20`, subtitle and icon `#00668A`, body `#3E484F` with `text-wrap: pretty`.

| Card | Title | Subtitle | Icon | Body |
|---|---|---|---|---|
| Left | Sees Your Screen | Screen-Aware | `desktop_windows` | Reads your active desktop window to answer spoken questions about what you are looking at—not a generic chatbot. |
| Right | Complete Privacy | 100% Local on Device | `lock` | Runs locally on macOS, Windows, and Linux. Zero cloud uploads, zero accounts, complete privacy. |

### 6.2 Voice palette

Max width 576px, padding 24px, 16px gap between its two rows, overflow hidden. A 64px gradient sits along the bottom edge, from `#38BDF8` 25% to transparent. Content stays above it.

**Top row** (space between, 16px gap):

- **Orb:** 44px circle, diagonal gradient `#7BD0FF` → `#38BDF8` → `#00668A` (top-left to bottom-right), border white 80%, md shadow. Icon `auto_awesome`, filled, white, 20px.
- **Text** (8px from orb): "Hey Glance", then "Listening locally..." in `#3E484F`.
- **Waveform pill:** height 40px, horizontal padding 16px, 4px gap.
- **Mic button:** 44px circle, `mic` icon 20px in `#00668A`.

**Waveform**, left to right. Bars are 4px wide with fully rounded ends.

| Item | Size | Color | Delay |
|---|---|---|---|
| Bar 1 | h 16 | `#00668A` | 0ms |
| Bar 2 | h 28 | `#38BDF8` | 120ms |
| Bar 3 | h 36 | `#00668A` | 240ms |
| Bar 4 | h 24 | `#38BDF8` | 360ms |
| Bar 5 | h 32 | `#00668A` | 480ms |
| Bar 6 | h 16 | `#3B6379` | 600ms |
| Dot 1 | 6 × 6 | `#00668A` 60% | static |
| Dot 2 | 6 × 6 | `#00668A` 40% | static |
| Dot 3 | 6 × 6 | `#00668A` 25% | static |

**Response strip** (padding 8px 16px, 16px gap, space between):

- Left: "Summon on any OS desktop. The palette expands when the answer arrives."
- Right: `⌘ / Ctrl + Shift + S`, never shrinks, `#3E484F`.

### 6.3 Primary button

- Label **Set Up Glance** with `arrow_forward` (16px), 8px gap, centered.
- Width 100% up to 448px, padding 16px 32px, full radius, lg shadow.
- Fill `#00668A`, text white. Hover fill `#004965`.
- Links to `../glance-setup/GlanceSetup.html`.

### 6.4 Preview pill

- `pip` icon (16px, `#00668A`) and **Preview Desktop Palette**, 8px gap.
- Padding 4px 16px. Hover fill solid white.
- Sits 16px below the primary button.
- Links to `../glance-palette/GlancePalette.html`.

### 6.5 Footer

- Outer: centered, 24px bottom and side padding.
- Pill: padding 8px 24px, 16px gap.
- Text **macOS · Windows · Linux · 100% Local** in `#3E484F`.
- Divider 1 × 16px, `#BDC8D1`.
- **Stop Glance** button: white 90%, border `#BDC8D1` 60%, padding 4px 16px, 4px gap, `stop_circle` icon (16px, `#BA1A1A`). Hover `#E3F3FF` 60%.

## 7. Motion

```css
@keyframes wavePulse {
  0%, 100% { transform: scaleY(0.45); opacity: 0.65; }
  50%      { transform: scaleY(1);    opacity: 1; }
}
.wave-bar { transform-origin: center; animation: wavePulse 1.35s ease-in-out infinite; }
@media (prefers-reduced-motion: reduce) { .wave-bar { animation: none; } }
```

| Token | Duration | Easing |
|---|---|---|
| state-change (hover, toggle) | 120ms | `cubic-bezier(0.2, 0, 0, 1)` |
| surface-enter | 280ms | `cubic-bezier(0.16, 1, 0.3, 1)` |
| surface-exit | 180ms | `cubic-bezier(0.4, 0, 1, 1)` |

The enter and exit tokens are defined but not used on this screen.

## 8. States and accessibility

| State | Mic icon | `aria-pressed` | Status text | Waveform |
|---|---|---|---|---|
| Listening (initial) | `mic` | true | Listening locally... | animating |
| Muted | `mic_off` | false | Tap mic to resume | paused, 50% opacity, scaleY 0.35 |
| Resumed | `mic` | true | Listening to voice... | animating |

- Focus: 2px `#00668A` outline on the mic, primary button and preview pill (primary button offset 2px).
- Decorative icons, glows and the waveform use `aria-hidden="true"`.
- The mic button is labelled "Toggle microphone". The palette is labelled "Glance Voice Palette Preview".

## 9. Responsive behavior

- **≥1024px:** three columns as above.
- **<1024px:** one column, in the order left card, palette and buttons, right card. The 32px center offset is removed.
- **<768px:** wordmark drops to 32px.

The code has no dedicated narrow-phone layout for the palette row, response strip or footer. Allow them to wrap below about 480px.

## 10. Known issues to fix when building

1. **Mic toggle changes the wrong text.** The script writes "Muted" or "Listening Ready" into `#voice-status-label`, which is the left card's "Screen-Aware" subtitle. Remove that line.
2. **Status text does not return to its original.** Use "Listening locally..." when resuming.
3. **Stop Glance does nothing.** It has no click handler. Define its behavior, and add a visible focus outline.
4. **Unused script.** `command-form`, `command-input` and `.quick-action-btn` do not exist on this screen. Delete that code.
5. **Live updates are silent to screen readers.** Add `aria-live="polite"` to the status text.

## 11. Implementation notes

- Built with Tailwind (CDN, with the `forms` and `container-queries` plugins). For production, compile Tailwind and keep the tokens above in the config.
- Class names use the prefix form, for example `bg-light-primary` and `text-light-on-surface`.
- The config overrides the default radius scale, so `rounded-lg` is 24px and `rounded-xl` is 32px.
- "100% Local" is a product promise. Self-host the fonts, icons and CSS in the shipped app, because the current code loads them from the network.

## 12. Acceptance checklist

- [ ] Matches the reference at 1280 × 1024
- [ ] All copy is exactly as written
- [ ] Side cards sit 32px above the palette
- [ ] Waveform animates, pauses on mute, and respects reduced motion
- [ ] Glow rises from the bottom without causing scrollbars
- [ ] All controls are reachable by keyboard with visible focus