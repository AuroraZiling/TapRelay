# TapRelay desktop

On Windows and macOS, lead with the destination and what a key does there.
Keep the frame stable at 900 × 500 and above. Use the existing Latte/Macchiato
semantic palette and native chrome. Group related rows on one surface. Give
actions and keycaps more emphasis than scope or help. Never hide a prerequisite
behind a tooltip. Only blocking failures warrant a red banner.

## Motion inventory

| Surface | Trigger and response | Reduced motion |
| --- | --- | --- |
| Frame and navigation | Hover, press and selection use the short control color transition (120 ms). Sidebar width follows the 200 ms ease-in-out layout transition. Navigation replaces content directly to preserve window hit areas. | Show destination immediately. |
| Tooltip groups | Keep the initial hover delay. Between adjacent icons in one row or column, slide the bubble to the new trigger in 120 ms, easing out. Keyboard focus and unrelated groups switch directly. | Switch directly. |
| Page scrolling | Fade content over 12 pt at each edge with more content beyond it. Keep scrollbars and jump destinations clear. | Follow scroll position directly. |
| Overview | Status text and listen/stop glyph switch immediately; the signal changes color. A matched input triggers the bounded status ripple. Full passthrough replaces the ordinary status with the exit instruction. | Static signal and text, no ripple. |
| Receivers and setup | Only active scanning shimmers and pending connections spin. Step changes replace content and advance the progress bar. The test updates the shortcut count in place; the status dot changes color on the first match using the shared 120 ms transition. | Static status, direct step and count updates. |
| Bindings | Switch thumb and segment selection follow the control transition. Highlight the active recording field and update its keys immediately. | Immediate selected and recording states. |
| Mapping editor | Use the 120 ms control colors for hover and press. Update the keycaps immediately on capture, manual selection and modifier changes. Add or remove the alternate shortcut directly to keep click targets aligned with recording. | Static hover, focus and recording cues. Update keys directly. |
| Application picker | Keep running apps in place. Toggle the check mark and count immediately; ease row hover, press and selection colors over 120 ms. Filtering and switching segments replace results directly and return to the top. | Immediate feedback without transitions. |
| Preferences | The theme selector slides one highlight between icons (150 ms). Language and report rate use the same select popover. Switches, tabs and buttons use the shared press and selection states. | Immediate selection, no slide. |
| Menus, dialogs and notices | Keep NSH focus and dismissal. Dialogs slide in and out over a stationary backdrop that fades in and out separately (200 ms). Toasts use the host's entrance and dismissal; progress spins only while pending. | No slide. The backdrop changes immediately. Static prompts and progress, no spin. |

No spring gestures or decorative loops. Hidden windows must not animate.
