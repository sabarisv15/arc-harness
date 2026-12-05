---
name: visualize
description: Inline charts and visual explanations (widgets). Load for charts, diagrams, small interactive visuals.
---

# Visualize

Inline charts and visual explanations in the chat. A full page or dashboard is `website-building`.

## Tools
- `render_widget` {html, title}: self-contained HTML or inline SVG, saved as a versioned artifact and shown inline.
- `chart_widget` (deferred): a chart straight from data rows when no custom layout is needed.
- Static image for files/reports: matplotlib in `bash`, save PNG, `validate_files`, then `share_file`.

## Chart choice
Over time: line. Categories: bar (horizontal for long labels). Part of whole (<= 5 parts): stacked bar or donut. Distribution: histogram/box. Relationship: scatter. One message per chart, stated in the title ("Revenue doubled since 2023").

## Rules
- Data inline and small (a few hundred points at most).
- Axis labels with units; bar axes start at zero; source and as-of date under the chart with a link.
- Font >= 12px, contrast >= 4.5:1, colorblind-safe palette (#0072B2 #E69F00 #009E73 #D55E00 #CC79A7), no 3D.
- Responsive SVG: viewBox and width 100%.
- Diagrams: SVG boxes and arrows, left to right, <= 12 nodes (or Mermaid inside the HTML).
- Look at it (`browser_session` screenshot of a preview, or `read` the PNG) before sending.
