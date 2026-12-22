# `DESIGN.md` — Arc / Zen-Inspired Browser (v2.0)

Authoritative single source of truth for visual tokens, component behavior, motion, work units, and edge cases in `arc-rs` / `sara.`.

## 0. Operating Contract
- Read §0, §2.0, §5, and the target WU row in §6 before every edit.
- Tokens in §2.0 are binding; never invent colors, radii, durations, or opacities.
- Reject diffs containing: opaque gray borders (`#ccc`/`#ddd`), `transition: all`, permanent top URL bar in non-Little-Arc windows, box-shadow on docked sidebar, focus ring on mouse click, hard-coded `#6B7AFF` where theme accent belongs, linear easing on sidebar hide/space switch/scope bounce, blank new-tab on `Ctrl/Cmd+T`, reload/stop rotation, or split-view drop zone on a 4-pane split.

## 2.0 Canonical Tokens
- Brand: `--color-primary: #6B7AFF`, `--color-primary-hover: #5463E8`, `--color-space-1: #3D2C8D`, `--color-space-2: #1A1A3E`
- Dark sidebar/surfaces: `--color-sidebar-bg: rgba(20,20,40,0.85)`, `--color-sidebar-border: rgba(255,255,255,0.08)`, `--color-tab-bg: transparent`, `--color-tab-hover: rgba(255,255,255,0.08)`, `--color-tab-active: rgba(255,255,255,0.14)`, `--color-text-primary: #FFFFFF`, `--color-text-secondary: rgba(255,255,255,0.65)`, `--color-text-muted: rgba(255,255,255,0.35)`, `--color-url-bar: rgba(255,255,255,0.1)`, `--color-favicon-border: rgba(255,255,255,0.15)`, `--color-pinned: #6B7AFF`
- Frosted glass (light): `Glass Light: rgba(255,255,255,0.7)`, `Glass Medium: rgba(255,255,255,0.5)`, `Glass Heavy: rgba(255,255,255,0.85)`, `Glass Dark: rgba(20,20,25,0.6)`, `Ink Primary: #1a1a1f`, `Ink Secondary: #54545a`, `Ink Muted: #8c8c93`, `Ink Inverse: #fafafa`
- Borders: `Border Glass: rgba(255,255,255,0.4)`, `Border Hairline: rgba(0,0,0,0.06)`, `Border Active: rgba(0,0,0,0.18)`, Sidebar right: `1px solid rgba(255,255,255,0.08)`
- Space gradients: Sunset `#ff7e5f → #feb47b` (default), Twilight `#7f5af0 → #e84393`, Aurora `#16f2b3 → #0db4f7`
- Radii: tab `8px`, card `12px`, panel `16px`, URL pill `10px`, Zen panel `18px`, pill `9999px`
- Elevation: `--shadow-overlay: 0 8px 32px rgba(0,0,0,0.08)` (hidden-sidebar overlay only)
- Motion: tab `120ms ease`, sidebar hide `150ms ease-out`, crossfade `85ms ease-in-out`, drop shrink `150ms ease`

## Work Units
- **WU-01** · Sidebar container (`EC-12`)
- **WU-02** · Sidebar hidden-state overlay (`EC-04`)
- **WU-03** · Favorites + Pinned + Today structure (`EC-01, EC-02, EC-03, EC-11`)
- **WU-04** · Tab row states (`EC-05`)
- **WU-05** · Space switcher bottom bar (`EC-11, EC-15`)
- **WU-06** · URL bar pill (`EC-13, EC-14`)
- **WU-07** · Command Bar (`EC-06`)
- **WU-08** · Split View static structure + pane bars (`EC-07, EC-08`)
- **WU-09** · Split View drag/drop zones (`EC-09, EC-10`)
- **WU-10** · Glance (`EC-16`)
- **WU-11** · Little Arc (`EC-16`)
- **WU-12** · Multi-select + keyboard nav
- **WU-13** · Theme runtime (`EC-17`)
- **WU-14** · Reduced motion + accessibility pass
