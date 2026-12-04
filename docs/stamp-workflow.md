# Stamp-focused workflow

## Purpose

Turn monochrome and near-monochrome raster artwork into a clean, black, transparent-background vector suitable for stamp and rubber engraving preparation.

## Main workflow

1. Open a raster image or a PDF and choose a PDF page.
2. Show the original and the vector preview side by side.
3. Adjust tracing parameters with a live preview.
4. Optionally select one or more regions with a rectangle or a freehand outline and use region-specific parameters (especially for lettering).
5. Compare the vector over the original with adjustable overlay opacity and preview color.
6. Undo changes or restore the original trace.
7. Export a black SVG with transparent background and no embedded raster data.

## Tracing controls

- Brightness threshold for converting gray pixels to black/white (implemented in `stamp_trace::threshold_bgra`).
- Speckle removal, with conservative defaults so dots and small lettering details are retained.
- Corner smoothing.
- Curve fitting / node optimization.
- Invert source.
- Element-width correction (expand/shrink filled black regions) is implemented as circular morphological dilation/erosion in source pixels; because physical document size is intentionally not set in this app, the control is source-pixel based, not millimetres.
- `stamp_trace::prepare_stamp_bgra` combines thresholding, speckle removal, inversion and width correction into one preprocessing call.
- The image-admission worker invokes this pipeline when `stampMode=true`, reading `stampThreshold`, `stampMinimumPixels`, `stampInvert` and `stampThicknessPixels` from command settings. The GUI exposes these controls, including direct numeric entry.
- The worker retains the original encoded bytes for the current single image (including clipboard imports). The **Apply settings** action reruns admission from those original bytes, so changing a threshold or disabling stamp mode does not repeatedly process an already modified raster. Reset and batch-mode entry release the retained source bytes.
- Reprocessing refreshes the source image presented to the GUI. A separate debounced live preview is not implemented yet.

## Lettering and regions

- Rectangle and freehand region selection (not implemented yet).
- Independent settings per selected region.
- Preserve the original letter shapes; do not OCR and replace text with fonts.
- Merge all traced regions into one compound vector path at export, retaining holes/counters.

## Preview and interaction

- Original and result panes side by side (not implemented yet).
- Independent zoom/pan, with a way to synchronize them.
- Overlay mode: source below, vector above; adjustable vector color and opacity (not implemented yet).
- Live preview with debouncing/cancellation so rapid slider movement does not freeze the UI (not implemented yet).
- Undo/redo and explicit restore-to-original-trace action.

## Output

- SVG only in the first focused version.
- Transparent background; black filled shapes.
- One compound path element, no groups/layers, no raster images, no multicolor shapes.
- Keep counters and internal holes in letters and artwork.

## Out of scope for the focused UI

- Batch processing.
- Multicolor tracing and palette editing.
- General-purpose segmentation and background-removal workflows.
- Manual recoloring and unrelated image-editing tools.
- Physical output-size setup.

## Repository findings and implementation constraints

- The existing OpenVector engine is a multi-stage image classification, segmentation, contour smoothing and curve-fitting pipeline. It does not expose Inkscape's brightness threshold, speckle, smooth-corners and optimize controls as direct one-to-one settings.
- A dedicated `export_stamp_svg` writer now emits one black compound `<path>` with `fill-rule="evenodd"`, intended to preserve holes/counters. Tests cover a simple shape and a nested black/white/black counter structure; full visual validation remains outstanding.
- The repository contains a PDF vector exporter, but the image-input decoder currently accepts PNG, BMP, JPEG, GIF and TIFF only. PDF page rasterization/import is a separate capability that must be added and tested.
- Preserve the existing engine and unrelated code until the focused workflow is verified. Hide unused features from the main UI rather than deleting shared processing components prematurely.

## Acceptance checks

- A black/white logo traces with no background and no embedded raster.
- Threshold and width-correction unit tests cover grayscale conversion, alpha compositing, inversion, speckle removal and simple morphology.
- Gray anti-aliased edges can be controlled by the threshold.
- Speckle removal does not silently erase small punctuation or letter counters at conservative settings.
- Lettering regions can use stricter fitting than the illustration.
- Overlay comparison makes contour drift visible at high zoom.
- Export contains one compound SVG path with correct holes and black fill.
- Undo/restore returns to the previous or original trace without reopening the source.
- PDF page selection rasterizes at sufficient resolution and produces the same downstream trace workflow as a raster input.
