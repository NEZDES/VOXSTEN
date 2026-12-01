---
version: alpha
name: VØXSTEN
description: A graphite and burgundy speech workspace by NZDS/SOFTWARE.
colors:
  graphite: "#121014"
  panel: "#1E1C22"
  rail: "#18161C"
  paper: "#F4F1EE"
  accent: "#8F2445"
  accent-text: "#F4B8C9"
  on-accent: "#FFFFFF"
  text: "#EEEAF1"
  text-muted: "#A59EAF"
typography:
  display:
    fontFamily: Georgia
    fontSize: 2.75rem
    fontWeight: 400
    lineHeight: 1.08
  reading:
    fontFamily: Georgia
    fontSize: 1.0625rem
    fontWeight: 400
    lineHeight: 1.68
  interface:
    fontFamily: Segoe UI
    fontSize: 0.875rem
    fontWeight: 400
    lineHeight: 1.5
rounded:
  sm: 6px
  md: 8px
  lg: 10px
spacing:
  xs: 4px
  sm: 8px
  md: 16px
  lg: 24px
  xl: 48px
components:
  primary-action:
    backgroundColor: "{colors.accent}"
    textColor: "{colors.on-accent}"
    rounded: "{rounded.md}"
  editorial-surface:
    backgroundColor: "{colors.graphite}"
    textColor: "{colors.text}"
---

## Overview

**VØXSTEN by NZDS/SOFTWARE. Sound into substance.** Start with a recording or an audio file. The result is a document to read, correct, summarize, copy or export. Capture is a short task; reading is the durable workspace. Keep status and causes visible, without putting inference settings in front of every action.

## Colors

`VoxstenTokens` is authoritative for both themes. Graphite grounds dark mode, warm paper grounds light mode, and burgundy identifies the primary action or selection. Use `accentText` rather than `accentFill` for links and small labels. Pair meaningful status colors with readable labels. Do not use glow, gradients, or a stack of nested panels to imply hierarchy.

## Typography

`VxType` owns role sizes, line heights and fallback fonts. Georgia sets the headline and the reading voice, Segoe UI sets controls and short copy, and Bahnschrift sets labels and timers. Use tabular numbers for timecodes. `VoxIcon` paints vectors; the Material icon font is not bundled. Every icon-only action needs a localized tooltip and accessible label.

## Layout

- Capture starts with Record and Import before source and fine adjustments. Present microphone, system and application audio by capability. The default-model setup appears only when relevant and reports actual transfer, cancel, and retry states.
- At 960 logical pixels the shell uses persistent desktop navigation; narrower windows use a compact header and bottom destinations. Library and document split only when the content has at least 860 logical pixels. On compact widths, entering a transcript opens a single reading route with a return to the library. Keep reading measure constrained on expanded windows.
- Playback belongs with the document. Copy and export stay near the title; editing, summaries and refinements act on the current document. Speaker correction, file details, and retry options do not belong in the capture workspace.
- Basic settings hold appearance, workflow defaults and model choice. Keep expert controls and optional integrations visibly separate. Preserve direct links to existing settings sections.

## Integration contract

- Real source, capture, progress, transcript and configuration state comes from `VoxstenController` and the existing FFI service. Mock data belongs only in widget/raster fixtures. Do not change storage identity, keyring namespaces, queue policy or inference contracts for layout changes.
- Say when external recognition sends audio to the configured server. Preserve existing privacy checks on refinement; do not decorate screens with unconditional local-processing claims.
- Keep existing commands reachable in contextual actions or advanced settings. Do not restore a permanent configuration toolbar.

## Visual baseline

Windows Flutter raster fixtures: `test/goldens/consumer_*.png`. Capture and transcript: 1440 × 900 and 412 × 892. Additional cases: compact Russian processing and 768 × 900 model management. These use a test-only backend and Windows fonts; they verify responsive rendering, not a native Android/iOS runner or service calls. Regenerate intentionally with `flutter test --no-pub test/consumer_workspace_visual_test.dart --update-goldens` on Windows.
