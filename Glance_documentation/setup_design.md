# Glance Setup Screen

Opens from **Set Up Glance** on the start screen (`../glance-setup/GlanceSetup.html`). Sizes are CSS px at the 768px window width, measured from the reference screenshot. Colours are sRGB.

## Goal
The user checks screen and microphone access, sees the engine and shortcut, then opens the desktop palette.

## Layout

```
┌ ● ● ●             ⠿ Glance Setup            100% Local ┐
├─────────────────────────────────────────────────────────┤
│ Configure Local Screen & Voice    [macOS Windows Linux] │
│ Enable desktop permissions once so…                     │
│ [ Screen Capture        ]  [ Microphone              ]  │
│ [ Local On-Device Engine]  [ Desktop Shortcut        ]  │
│ ─────────────────────────────────────────────────────── │
│ ← Back                [ Finish & Open Desktop Palette → ]│
└─────────────────────────────────────────────────────────┘
```

| Area | Spec |
|---|---|
| Window | 768 wide, about 672 tall, centred, radius 32, white 70%, 1px white border, 40px blur, 2xl shadow |
| Title bar | 56 high, 1px bottom divider; 32px side padding |
| Window dots | 12px, 8px apart |
| Title | Centred 12px dot-grid icon (primary), 8px gap, "Glance Setup" |
| Content | 32px padding |
| Heading row | Heading and copy left (copy max 400, two lines); OS switch right, centred on this block |
| Card grid | 2 columns, 16px gap, about 28px below the copy; cards about 343 × 184 (top) and 343 × 180 (bottom) |
| Footer | Divider 24px below cards; buttons 8px below divider; Back left, primary right |

## Colours
| Token | Value | Use |
|---|---|---|
| Primary | `#00668A` | Icons, selected segment, badges, "100% Local", Finish |
| Primary hover | `#004965` | Finish hover |
| Text | `#1B1D21` | Headings, footnotes |
| Text secondary | `#3E484F` | Body, Back |
| Outline | `#BDC8D1` | Outline buttons, switch, key cap |
| Divider | `#E3E9EC` | Title bar and footer |
| Badge fill | `#E3F3FF` | Badges, button hover |
| Card | white 85% | Cards |
| Dots | `#CD5A57`, `#F4B35E`, `#518CA7` | Left to right |
| Background | `#ECF6FF` to `#B5E2FF` | Sky gradient with bottom glow |

## Type
| Element | Style |
|---|---|
| Page heading | Hubot Sans 600, 24/30 |
| Window title, card titles, Finish | Hubot Sans 600, 16 |
| Body | Commissioner 400, 14/21 |
| Buttons, segments, badges, footnotes | Commissioner 500, 12/16 |
| "100% Local", "Offline", shortcut | Reddit Mono 500, 12/16 |

## Components
- **OS switch:** white pill, 32 high, 1px outline, 3px inner padding. Segments macOS, Windows, Linux; selected is primary with white text.
- **Card:** radius 24, padding 24, lg shadow. Header: 18px icon, title, badge or key cap on the right. Footnote or button sits at the bottom.
- **Badge:** badge fill, primary text, full radius, padding 4 × 8.
- **Key cap:** white, 1px outline, radius 6, padding 4 × 8.
- **Outline button:** 26 high, padding 4 × 16, full radius, 14px primary icon.
- **Finish button:** 324 × 38–40, full radius, white text, trailing arrow.
- **Back:** text button with leading arrow.

## Cards
| Card | Icon | Right side | Bottom |
|---|---|---|---|
| Screen Capture | `desktop_windows` | Ready | Verify Access (`verified_user`) |
| Microphone | `mic` | Ready | Test Mic (`settings_voice`) |
| Local On-Device Engine | `memory` | Offline | Local model verified (`check_circle`) |
| Desktop Shortcut | `keyboard` | `⌘ + Shift + S` | Works over any app (`bolt`) |

## Copy
- **Heading:** Configure Local Screen & Voice
- **Intro:** Enable desktop permissions once so Glance can see your screen and answer locally on any OS.
- **Screen Capture:** Reads your active window only when you summon the palette. Frames stay in local memory and are never saved.
- **Microphone:** Captures your spoken question locally when the floating desktop palette appears.
- **Local On-Device Engine:** Vision and speech models run 100% locally on your CPU, GPU, or NPU with zero cloud calls.
- **Desktop Shortcut:** Press anywhere on your OS desktop to summon the floating palette and expand answers in place.

## Behaviour
- **OS switch:** macOS shows `⌘ + Shift + S`. Windows and Linux show `Ctrl + Shift + S`.
- **Verify Access / Test Mic:** badge shows "Checking…", then "Ready" or "No access". The browser stream stops immediately.
- **Back:** returns to the start screen. **Finish:** opens the palette.

## Responsive and accessibility
- Below 640px the cards stack, and the footer stacks with Finish on top.
- OS buttons use `aria-pressed`, permission badges use `aria-live`, and controls show a 2px focus outline.

## Before shipping
- "Ready" shows before any check has run, as in the mock. Start at "Not checked" in the real app.
- "Offline" and "Local model verified" are static. Connect them to the real engine.
- Replace browser permission stand-ins with native OS calls.
- Set the Back link to the start screen's real path.
- Self-host fonts and icons so the app works offline.