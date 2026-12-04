# VØXSTEN — Industrial Editorial

## Direction
A working audio instrument, not a landing page. Adapt principles from OP–XY (neutral stepped graphite, grouped keys, clear display), Field System / TP–7 (silver chassis, dark display, decisive transport), TX–6 (aligned channel strips), EP–133 (functional legends). Do not reproduce hardware imagery or trademarks in the app.

## Shared contract
- Parent owns `industrial.css`, shell integration and `+page.svelte`. Import industrial.css after workstation.css and shell.css.
- Neutral dark tokens: bg #141414, surface #202020, inset #191919, raised #2a2a2a, border #3b3b3b, text #ededed. All neutral surfaces R=G=B.
- Neutral light: bg #dcdcdc, surface #eeeeee, inset #e3e3e3, raised #fafafa, border #bdbdbd, text #202020.
- Burgundy #8f2445, hover #a83054, dark accent text #e9afbf, light accent text #7e1d3b. Use for meaningful actions, selection, recording and errors, never tint base surfaces.
- Display tokens `--display-bg:#101010`, `--display-text:#ededed`, `--display-muted:#a8a8a8`, `--display-border:#3b3b3b` remain dark in both themes.
- Segoe UI controls, Cascadia/Consolas tabular technical data, Georgia transcript only. Headings are compact sans, not oversized editorial heroes.
- 4px spacing base; 3px/5px/7px radii; 36px desktop controls, 44px touch targets. Fine borders, subtle top-edge inset highlights; no glow/glass/decorative gradients.
- Existing shared `ui-*` classes and Icon.svelte SVG system. Native semantic inputs may remain but must be fully styled (appearance:none); no browser-default chrome.
- One main scroll owner; no nested page-sized scrolling. Menus/dialog content can scroll when viewport-constrained. Preserve visible focus, disabled/selected states, keyboard behavior and reduced motion.
- 390px minimum: one column for dense panels, wrap actions, no horizontal document overflow. No fixed minimum-width desktop grids.
- No fabricated waveform, knobs or telemetry. Show real values from existing props/IPC; unavailable means unavailable. Preserve every callback and scenario, RU/EN, bulk delete semantics and capture state.

## Ownership — one implementation pass
1. HomeWorkspace.svelte + HistoryWorkspace.svelte: compact recording/import workstation, dense archive.
2. SettingsWorkspace.svelte: models/runtime/settings, real telemetry and actions.
3. AudioPlayer.svelte + AsrCompare.svelte: playback transport and laboratory comparison.
4. AppRail.svelte + CaptureBar.svelte + RecordingOptionsPopover.svelte: instrument navigation/capture controls.
Parent: tokens, Dropdown / ErrorNotice shared treatment, shell/transcript/dialog integration, preview and acceptance capture. No overlapping edits or nested delegation. No backend, storage, sidecar or Android edits. No native build. Preserve current accepted transport and REFINED/HARVEST behavior.

## Verification / stop
One integration, one visual pass of main screens dark/light, recording states and 390px. At most one correction. Frontend checks/tests once after integration, rerun only a failing affected check. Deliver live mock-IPC frontend preview (explicitly not real recording), contact sheets and local commit. No push/publication; stop for owner art-direction acceptance.
