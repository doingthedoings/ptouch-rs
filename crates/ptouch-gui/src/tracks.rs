// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 Huang Rui <vowstar@gmail.com>

//! Multi-label track model and backward-compatible `.ptl` project persistence.
//!
//! Each project holds one or more stacked [`LabelTrack`] rows (like audio tracks
//! in Audacity). Single-label projects without manual widths serialize as 100%
//! standard upstream `.ptl` documents; multi-label projects or labels with a
//! manual width append an optional `[studio]` section ignored by older readers.

use serde::{Deserialize, Serialize};

use ptouch_render::bitmap::LabelBitmap;
use ptouch_render::document::{
    ContentGeometry, ElementBounds, LabelDocument, LabelElement,
};

/// Minimum allowed manual label width in millimeters.
pub const MIN_MANUAL_WIDTH_MM: f64 = 8.0;
/// Maximum allowed manual label width in millimeters.
pub const MAX_MANUAL_WIDTH_MM: f64 = 500.0;
/// Default visual placeholder width (mm) shown for an empty auto-width label.
pub const EMPTY_LABEL_DISPLAY_MM: f32 = 38.0;

/// One label row in the stacked multi-label canvas.
pub struct LabelTrack {
    /// Stable monotonic identifier for egui IDs and texture keys.
    pub id: u64,
    /// User-visible label name (e.g. "Label 1").
    pub name: String,
    /// Elements belonging to this label.
    pub elements: Vec<LabelElement>,
    /// When `Some(mm)`, auto-width is disabled and the label uses this fixed width.
    pub manual_width_mm: Option<f64>,
    /// Whether custom left/right margins are enabled for this label.
    pub custom_margins: bool,
    /// When true, left and right margins stay synchronized.
    pub equal_margins: bool,
    /// Left margin in millimeters (applied when `custom_margins` is true).
    pub margin_left_mm: f64,
    /// Right margin in millimeters (applied when `custom_margins` is true).
    pub margin_right_mm: f64,
    /// When true, this track and the immediately following track are joined into
    /// a single double-height editable label that prints as Top + Bottom strips.
    pub joined_with_next: bool,
    /// Whole-label horizontal mirror for this track.
    pub flip_h: bool,
    /// Whole-label vertical mirror for this track.
    pub flip_v: bool,
    /// Cached rendered 1-bit bitmap for this track.
    pub preview_bitmap: Option<LabelBitmap>,
    /// Cached GPU texture for this track.
    pub preview_texture: Option<egui::TextureHandle>,
    /// Element bounding boxes in print pixels.
    pub preview_bounds: Vec<ElementBounds>,
    /// Oriented content bounds in print pixels.
    pub preview_content_bounds: Vec<ContentGeometry>,
    /// Diagnostics produced while rendering this track.
    pub preview_diagnostics: Vec<String>,
    /// Whether this track needs re-rendering.
    pub needs_rerender: bool,
}

impl LabelTrack {
    pub fn new(id: u64, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            elements: Vec::new(),
            manual_width_mm: None,
            custom_margins: false,
            equal_margins: true,
            margin_left_mm: 2.0,
            margin_right_mm: 2.0,
            joined_with_next: false,
            flip_h: false,
            flip_v: false,
            preview_bitmap: None,
            preview_texture: None,
            preview_bounds: Vec::new(),
            preview_content_bounds: Vec::new(),
            preview_diagnostics: Vec::new(),
            needs_rerender: true,
        }
    }

    /// Physical width of this track in millimeters, from its rendered bitmap,
    /// manual width override, or default empty width.
    pub fn display_width_mm(&self, dpi: u16) -> f32 {
        if let Some(manual) = self.manual_width_mm {
            return manual as f32;
        }
        if let Some(bm) = &self.preview_bitmap {
            return bm.width() as f32 * 25.4 / f32::from(dpi.max(1));
        }
        EMPTY_LABEL_DISPLAY_MM
    }

    /// Active left and right margins (mm), or `(0.0, 0.0)` when custom margins are off.
    pub fn effective_margins_mm(&self) -> (f64, f64) {
        if self.custom_margins {
            let l = self.margin_left_mm.clamp(0.0, 100.0);
            let r = if self.equal_margins {
                l
            } else {
                self.margin_right_mm.clamp(0.0, 100.0)
            };
            (l, r)
        } else {
            (0.0, 0.0)
        }
    }

    /// True when this track has printable content (either elements or a manual canvas).
    pub fn has_printable_elements(&self) -> bool {
        !self.elements.is_empty()
    }
}

/// Optional `[studio]` extension table stored inside `.ptl` files when a project
/// has multiple tracks or manual label widths.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
struct StudioExtension {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    active_track: Option<usize>,
    #[serde(default)]
    tracks: Vec<SerializedTrack>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
struct SerializedTrack {
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    manual_width_mm: Option<f64>,
    #[serde(default)]
    custom_margins: bool,
    #[serde(default = "default_true")]
    equal_margins: bool,
    #[serde(default)]
    margin_left_mm: f64,
    #[serde(default)]
    margin_right_mm: f64,
    #[serde(default)]
    joined_with_next: bool,
    #[serde(default)]
    flip_h: bool,
    #[serde(default)]
    flip_v: bool,
    #[serde(default)]
    elements: Vec<LabelElement>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize)]
struct StudioProbe {
    studio: Option<StudioExtension>,
}

/// Loaded project data: primary [`LabelDocument`] header plus all tracks.
pub struct LoadedProject {
    pub document: LabelDocument,
    pub tracks: Vec<LoadedTrack>,
    pub active_track: usize,
}

pub struct LoadedTrack {
    pub name: String,
    pub manual_width_mm: Option<f64>,
    pub custom_margins: bool,
    pub equal_margins: bool,
    pub margin_left_mm: f64,
    pub margin_right_mm: f64,
    pub joined_with_next: bool,
    pub flip_h: bool,
    pub flip_v: bool,
    pub elements: Vec<LabelElement>,
}

/// Serialize a multi-track project to a backward-compatible `.ptl` TOML string.
///
/// Single-track projects without manual width serialize verbatim using
/// [`LabelDocument::to_toml_string`] so upstream CLI and older GUI builds read
/// them identically.
pub fn serialize_project_toml(
    base_doc: &LabelDocument,
    tracks: &[LabelTrack],
    active_track: usize,
) -> Result<String, String> {
    // Track 0 always forms the standard top-level LabelDocument.
    let mut primary = base_doc.clone();
    if let Some(first) = tracks.first() {
        primary.elements = first.elements.clone();
        primary.flip_h = first.flip_h;
        primary.flip_v = first.flip_v;
    }
    let mut toml_str = primary.to_toml_string().map_err(|e| e.to_string())?;

    let needs_extension = tracks.len() > 1
        || tracks.first().is_some_and(|t| {
            t.manual_width_mm.is_some()
                || t.custom_margins
                || t.joined_with_next
                || t.name != "Label 1"
        });

    if needs_extension {
        let ext = StudioExtension {
            active_track: Some(active_track.min(tracks.len().saturating_sub(1))),
            tracks: tracks
                .iter()
                .map(|t| SerializedTrack {
                    name: t.name.clone(),
                    manual_width_mm: t.manual_width_mm,
                    custom_margins: t.custom_margins,
                    equal_margins: t.equal_margins,
                    margin_left_mm: t.margin_left_mm,
                    margin_right_mm: t.margin_right_mm,
                    joined_with_next: t.joined_with_next,
                    flip_h: t.flip_h,
                    flip_v: t.flip_v,
                    elements: t.elements.clone(),
                })
                .collect(),
        };
        #[derive(Serialize)]
        struct Wrapper {
            studio: StudioExtension,
        }
        let ext_toml = toml::to_string(&Wrapper { studio: ext }).map_err(|e| e.to_string())?;
        toml_str.push('\n');
        toml_str.push_str(&ext_toml);
    }

    Ok(toml_str)
}

/// Parse a `.ptl` TOML string into a [`LoadedProject`].
///
/// Standard upstream `.ptl` files load cleanly as a single track (`Label 1`).
/// Multi-track `.ptl` files restore every track's elements, name, mirrors, and
/// manual width.
pub fn parse_project_toml(text: &str) -> Result<LoadedProject, String> {
    let document = LabelDocument::from_toml_str(text).map_err(|e| e.to_string())?;
    let probe: StudioProbe = toml::from_str(text).unwrap_or(StudioProbe { studio: None });

    if let Some(studio) = probe.studio
        && !studio.tracks.is_empty()
    {
        let mut tracks = Vec::with_capacity(studio.tracks.len());
        for (i, t) in studio.tracks.into_iter().enumerate() {
            let mut doc_check = document.clone();
            doc_check.elements = t.elements;
            doc_check.decode_image_caches().map_err(|e| e.to_string())?;
            tracks.push(LoadedTrack {
                name: if t.name.trim().is_empty() {
                    format!("Label {}", i + 1)
                } else {
                    t.name
                },
                manual_width_mm: t
                    .manual_width_mm
                    .filter(|w| w.is_finite() && *w >= MIN_MANUAL_WIDTH_MM),
                custom_margins: t.custom_margins,
                equal_margins: t.equal_margins,
                margin_left_mm: if t.margin_left_mm.is_finite() {
                    t.margin_left_mm.clamp(0.0, 100.0)
                } else {
                    2.0
                },
                margin_right_mm: if t.margin_right_mm.is_finite() {
                    t.margin_right_mm.clamp(0.0, 100.0)
                } else {
                    2.0
                },
                joined_with_next: t.joined_with_next,
                flip_h: t.flip_h,
                flip_v: t.flip_v,
                elements: doc_check.elements,
            });
        }
        let active_track = studio
            .active_track
            .unwrap_or(0)
            .min(tracks.len().saturating_sub(1));
        return Ok(LoadedProject {
            document,
            tracks,
            active_track,
        });
    }

    let track = LoadedTrack {
        name: "Label 1".to_string(),
        manual_width_mm: None,
        custom_margins: false,
        equal_margins: true,
        margin_left_mm: 2.0,
        margin_right_mm: 2.0,
        joined_with_next: false,
        flip_h: document.flip_h,
        flip_v: document.flip_v,
        elements: document.elements.clone(),
    };
    Ok(LoadedProject {
        document,
        tracks: vec![track],
        active_track: 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ptouch_render::document::{DEFAULT_DOCUMENT_VERSION, LabelObject, ObjectContent, TextBox};

    fn sample_doc(text: &str) -> LabelDocument {
        LabelDocument {
            version: DEFAULT_DOCUMENT_VERSION,
            tape_width_mm: 24,
            dpi: 180,
            font_name: "DejaVuSans".into(),
            font_margin: 0,
            flip_h: false,
            flip_v: false,
            elements: vec![LabelElement::Object(LabelObject {
                frame: TextBox::default(),
                content_box: None,
                layout: None,
                sequence: None,
                scene: None,
                rotation: 0.0,
                flip_h: false,
                flip_v: false,
                border: None,
                content: ObjectContent::Text {
                    content: text.into(),
                    font_size: Some(24.0),
                    align: ptouch_render::text::TextAlign::Left,
                    styles: Vec::new(),
                    line_spacing: ptouch_render::text::DEFAULT_LINE_SPACING,
                    vertical: false,
                    effect: ptouch_render::text::TextEffect::default(),
                },
            })],
        }
    }

    #[test]
    fn single_auto_track_serializes_as_standard_upstream_ptl() {
        let doc = sample_doc("Hello");
        let mut track = LabelTrack::new(1, "Label 1");
        track.elements = doc.elements.clone();

        let toml = serialize_project_toml(&doc, &[track], 0).unwrap();
        assert!(
            !toml.contains("[studio]"),
            "single default track should remain pure upstream TOML"
        );
        let parsed = parse_project_toml(&toml).unwrap();
        assert_eq!(parsed.tracks.len(), 1);
        assert_eq!(parsed.tracks[0].name, "Label 1");
        assert_eq!(parsed.tracks[0].manual_width_mm, None);
    }

    #[test]
    fn multi_track_project_round_trips_and_remains_readable_by_label_document() {
        let doc = sample_doc("First");
        let mut t1 = LabelTrack::new(1, "Panel A");
        t1.elements = doc.elements.clone();
        t1.manual_width_mm = Some(65.0);

        let mut t2 = LabelTrack::new(2, "Panel B");
        t2.elements = sample_doc("Second").elements;
        t2.flip_h = true;

        let toml = serialize_project_toml(&doc, &[t1, t2], 1).unwrap();
        // Upstream LabelDocument parser still succeeds on the multi-track file!
        let upstream = LabelDocument::from_toml_str(&toml).unwrap();
        assert_eq!(upstream.elements.len(), 1);

        let loaded = parse_project_toml(&toml).unwrap();
        assert_eq!(loaded.tracks.len(), 2);
        assert_eq!(loaded.active_track, 1);
        assert_eq!(loaded.tracks[0].name, "Panel A");
        assert_eq!(loaded.tracks[0].manual_width_mm, Some(65.0));
        assert_eq!(loaded.tracks[1].name, "Panel B");
        assert!(loaded.tracks[1].flip_h);
    }

    #[test]
    fn custom_margins_and_double_height_span_round_trip_and_split_for_printing() {
        use std::sync::mpsc;
        use crate::app::PtouchApp;
        use crate::state::AppState;

        let mut state = AppState {
            tape_width_mm: 24,
            tape_width_px: 128,
            ..Default::default()
        };
        state.add_text();
        state.custom_margins = true;
        state.equal_margins = false;
        state.margin_left_mm = 4.0;
        state.margin_right_mm = 7.0;
        state.add_track();
        state.add_text();

        // Join track 0 + track 1 into one double-height 256-px label.
        state.toggle_join_track(0);
        assert!(state.tracks[0].joined_with_next);
        assert!(state.is_track_absorbed_by_prev(1));
        assert_eq!(state.active_tape_width_px(), 256);

        // Print Preview should emit TWO strips: Top Half and Bottom Half, each 128 px tall.
        let (_tx, rx) = mpsc::channel();
        let mut app = PtouchApp::from_parts(state, rx);
        app.refresh_print_preview_items();
        assert_eq!(app.state.print_preview.editor_items.len(), 2);
        assert!(app.state.print_preview.editor_items[0].summary.contains("Top Half"));
        assert!(app.state.print_preview.editor_items[1].summary.contains("Bottom Half"));
        let top_img = app.state.print_preview.editor_items[0]
            .color_image
            .as_ref()
            .unwrap();
        let bot_img = app.state.print_preview.editor_items[1]
            .color_image
            .as_ref()
            .unwrap();
        assert_eq!(top_img.size[1], 128);
        assert_eq!(bot_img.size[1], 128);
        assert_eq!(top_img.size[0], bot_img.size[0]);

        // Round-trip through .ptl TOML preserves custom margins + joined flag.
        app.state.sync_active_track_out();
        let toml = serialize_project_toml(&app.state.document(), &app.state.tracks, 0).unwrap();
        let loaded = parse_project_toml(&toml).unwrap();
        assert!(loaded.tracks[0].custom_margins);
        assert!(!loaded.tracks[0].equal_margins);
        assert!((loaded.tracks[0].margin_left_mm - 4.0).abs() < 1e-6);
        assert!((loaded.tracks[0].margin_right_mm - 7.0).abs() < 1e-6);
        assert!(loaded.tracks[0].joined_with_next);

        // Splitting returns to 128 px single height and separates bottom elements back to track 1.
        app.state.toggle_join_track(0);
        assert!(!app.state.tracks[0].joined_with_next);
        assert_eq!(app.state.active_tape_width_px(), 128);
    }

    #[test]
    fn clipboard_copy_paste_places_element_at_mouse_pointer_across_tracks() {
        use crate::state::AppState;

        let mut state = AppState::default();
        state.add_text();
        assert!(state.copy_selected_to_clipboard());
        assert_eq!(state.clipboard_elements.len(), 1);

        state.add_track();
        assert_eq!(state.active_track, 1);
        assert_eq!(state.elements.len(), 0);

        // Hover pointer over track 1 at (15.0 mm, 4.0 mm) and paste.
        state.last_canvas_pointer_mm = Some((1, 15.0, 4.0));
        assert!(state.paste_from_clipboard_at_pointer());
        assert_eq!(state.elements.len(), 1);
        let pasted = state.elements[0].as_object().unwrap();
        assert!((pasted.frame.x_mm - 15.0).abs() < 1e-6);
    }

    #[test]
    fn custom_margins_enforce_bounds_and_horizontal_align_centers_free_text() {
        use crate::state::AppState;
        use ptouch_render::text::TextAlign;

        let mut state = AppState {
            tape_width_mm: 24,
            tape_width_px: 128,
            ..Default::default()
        };
        state.add_text();
        state.set_track_manual_width(0, Some(90.0));
        {
            let obj = state.elements[0].as_object_mut().unwrap();
            obj.frame.x_mm = 40.0;
            obj.frame.width_mm = 70.0;
            obj.content_box.as_mut().unwrap().width_mm = 70.0;
        }
        state.custom_margins = true;
        state.equal_margins = true;
        state.margin_left_mm = 15.0;
        state.margin_right_mm = 15.0;
        // Usable width is 90 - 30 = 60 mm; oversized 70 mm object at x=40 must shrink and clamp!
        state.enforce_custom_margins();
        let obj = state.elements[0].as_object().unwrap();
        assert!(obj.frame.width_mm <= 60.0 + 1e-4);
        assert!(obj.frame.x_mm + obj.frame.width_mm <= 60.0 + 1e-4);

        // Shrink object to 20 mm wide and horizontally center within the 60 mm usable area.
        {
            let obj = state.elements[0].as_object_mut().unwrap();
            obj.frame.width_mm = 20.0;
            obj.content_box.as_mut().unwrap().width_mm = 20.0;
            obj.frame.x_mm = 0.0;
        }
        let usable = state.active_usable_width_mm();
        let obj = state.elements[0].as_object_mut().unwrap();
        assert!(crate::alignment::align_free_horizontal(
            obj,
            usable,
            TextAlign::Center
        ));
        assert!((obj.frame.x_mm - 20.0).abs() < 1e-4);
        assert!(crate::alignment::align_free_horizontal(
            obj,
            usable,
            TextAlign::Right
        ));
        assert!((obj.frame.x_mm - 40.0).abs() < 1e-4);
    }

    #[test]
    fn stacked_tracks_move_objects_manual_width_and_batch_print_all_labels() {
        use std::sync::mpsc;
        use crate::app::PtouchApp;
        use crate::state::{AppState, PrinterCommand, PrinterTarget};

        let (cmd_tx, cmd_rx) = mpsc::channel();
        let (_resp_tx, resp_rx) = mpsc::channel();
        let mut frame = [0u8; 32];
        frame[0] = 0x80;
        frame[1] = 0x20;
        frame[2] = b'B';
        frame[3] = 0x30;
        frame[4] = 0x7f;
        frame[10] = 24;
        frame[11] = 0x01;
        let bt_status = ptouch_core::PrinterStatus::from_bytes(&frame);

        let mut state = AppState {
            printer_cmd_tx: Some(cmd_tx),
            printer_connected: true,
            printer_target: PrinterTarget::Bluetooth {
                name: "PT-E560BT_4402".into(),
                address: "20:70:6A:20:00:00".into(),
            },
            preview_status: bt_status,
            tape_width_mm: 24,
            tape_width_px: 128,
            printer_max_px: 128,
            printer_dpi: 180,
            ..Default::default()
        };
        // Track 0 gets two objects; Track 1 starts empty.
        state.add_text();
        state.add_text();
        assert_eq!(state.tracks.len(), 1);
        assert_eq!(state.active_track, 0);

        state.add_track();
        assert_eq!(state.tracks.len(), 2);
        assert_eq!(state.active_track, 1);
        assert!(state.elements.is_empty());

        // Activate Track 0 and move object 1 into Track 1; Track 1 becomes active!
        state.activate_track(0);
        assert_eq!(state.elements.len(), 2);
        let moved_idx = state.move_element_to_track(0, 1, 1, 12.0, 2.0);
        assert_eq!(moved_idx, Some(0));
        assert_eq!(state.active_track, 1);
        assert_eq!(state.elements.len(), 1);
        assert_eq!(state.tracks[0].elements.len(), 1);

        // Manually widen Track 1 to 60 mm (disables auto-width).
        state.set_track_manual_width(1, Some(60.0));
        assert_eq!(state.manual_width_mm, Some(60.0));

        // Print Preview should render BOTH tracks and submit a 2-page PrintBatch!
        let mut app = PtouchApp::from_parts(state, resp_rx);
        app.refresh_print_preview_items();
        assert_eq!(app.state.print_preview.active_items().len(), 2);
        assert!(
            (app.state.print_preview.active_items()[1].length_mm - 60.0).abs() < 0.5,
            "manual 60 mm label width should be reflected in Print Preview"
        );

        app.submit_print_preview_job(None);
        match cmd_rx.try_recv().expect("expected PrintBatch") {
            PrinterCommand::PrintBatch { raster_rows, .. } => {
                assert_eq!(raster_rows.len(), 2);
            }
            _ => panic!("expected 2-label PrintBatch"),
        }

        // Delete Track 1 cleanly leaves Track 0 active with its 1 object intact.
        app.state.delete_track(1);
        assert_eq!(app.state.tracks.len(), 1);
        assert_eq!(app.state.active_track, 0);
        assert_eq!(app.state.elements.len(), 1);
    }
}
