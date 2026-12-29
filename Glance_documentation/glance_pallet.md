# Glance: desktop listening panel

## 1. Overview
Glance is a screen-aware voice assistant that answers on the device. The panel floats over the desktop: press a shortcut, ask aloud, read the answer, copy it, get back to work.

Principles:
- **Glanceable.** The answer is the largest body text, with the key fact highlighted.
- **Trustworthy.** Local processing and the answer's source are always visible.
- **Unobtrusive.** It never takes over the screen.

## 2. Desktop window behaviour
These are proposed; the screenshot shows only the panel's appearance.

| Property | Spec |
|---|---|
| Window | Frameless, transparent background, always on top |
| Size | 575 px wide; height fits content, max 70% of screen (then the answer scrolls) |
| Position | Top centre, 48 px below the menu bar or screen top, on the active display |
| Moving | Drag by the header; remember position per display |
| Taskbar / Dock | No entry; lives in the menu bar or system tray |
| Shortcut | `⌘ + Shift + S` (macOS), `Ctrl + Shift + S` (Windows/Linux), user-changeable |
| Dismiss | `Esc` or the shortcut again; stays open while listening or processing |
| Focus | Takes keyboard focus on open and returns it on close |

Capture the active window *before* the panel takes focus, so Glance reads the right content.

## 3. Colour
Sampled from the screenshot or matched by eye.

| Token | Value | Use |
|---|---|---|
| `--primary` | `#2A6487` | Subtitle, highlight, primary button, dark wave bars |
| `--accent` | `#62BAF3` | Live dot, mid wave bars |
| `--accent-soft` | `#8FCEFA` | Light wave bars |
| `--orb` | `#78C4F7` → `#3E84AE` | Orb gradient, top to bottom |
| `--surface` | `#FCFDFF` → `#DCF0FC` | Panel gradient, top to bottom |
| `--text` | `#1B1D21` | Title, transcript, answer |
| `--text-muted` | `#454B52` | Privacy label, shortcut |

## 4. Typography
The fonts are visual matches; confirm them against the source file.

- UI: `"Hanken Grotesk", system-ui, sans-serif`
- Title: `"Bricolage Grotesque", system-ui, sans-serif`
- Transcript label and shortcut: `"JetBrains Mono", ui-monospace, monospace`

Bundle the fonts with the app so it works offline.

| Style | Size / line | Weight |
|---|---|---|
| Title | 18 / 22 | 700 |
| Subtitle | 13 / 18 | 500 |
| Transcript | 15 / 22 | 400 |
| Answer | 17 / 27 | 400, highlight 700 |
| Label, button, shortcut | 13 / 18 | 500 |

## 5. Layout
```
┌──────────────────────────────────────────────┐
│ (orb) Glance Listening       [waveform] (mic)│
│       Screen-aware · 100% Local              │
│ ╭ ● Live Transcript         shortcut ──────╮ │
│ ╰ "When is the public release?" |──────────╯ │
│ 🔒 Answered locally        From active window│
│ Answer text with highlighted fact            │
│ [Copy Answer]                    [Ask Again] │
└──────────────────────────────────────────────┘
```
Padding 28 px; section gaps 20–32 px; content left-aligned.

Radii: panel 44, transcript 32, pills and buttons full. Panel border: 1 px white. Shadow: `0 16px 40px rgba(30,60,90,.14)`.

## 6. Components
- **Orb:** 48 px circle, white sparkle icon, soft blue glow.
- **Waveform:** 11 rounded bars in a 124 × 44 pill; follows live mic level.
- **Mic button:** 44 px white circle; stops or starts listening.
- **Transcript:** inset well with live dot and blinking caret.
- **Source row:** lock icon and privacy text left, source right.
- **Copy Answer:** white pill, 36 px high.
- **Ask Again:** `--primary` pill, white text, 36 px high.

## 7. States
| State | Title | Behaviour |
|---|---|---|
| Listening | Glance Listening | Waveform and caret animate; answer hidden |
| Processing | Glance Thinking | Waveform settles; progress shimmer |
| Answered | Glance | Answer shown; waveform idle; mic off |
| Copied | Glance | Button reads "Copied" for 2 s |
| Not found | Glance | "I couldn't find that in the active window." |
| No permission | Glance | Explain the missing access; button opens system settings |

The screenshot shows "Listening" together with a finished answer. These states separate the two.

## 8. Motion and accessibility
- Panel fades and rises 8 px in 160 ms; fades out in 120 ms.
- With reduced motion, use a static waveform and no rise.
- All controls are keyboard reachable with a 2 px `--primary` focus ring.
- Icon buttons have labels; screen readers announce the finished answer once.
- Listening is shown by text as well as motion and colour.

## 9. Privacy
- Show "100% Local" and "Answered locally on device" only when both are true. No screen or audio data leaves the device.
- Mic is active only while listening, and screen content is read only on request.
- Discard audio and screen captures after answering.