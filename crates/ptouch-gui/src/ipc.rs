// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 Huang Rui <vowstar@gmail.com>

//! Local Unix-socket IPC bridge allowing `ptouch-mcp` (and local AI agents) to
//! inspect live printer/canvas state and push multi-label batches directly into
//! a running `ptouch-gui` window with Undo support.
//!
//! Security & safety:
//! - Listens strictly on a local per-user Unix domain socket (`0600` perms,
//!   `$XDG_RUNTIME_DIR/ptouch-gui.sock` or `/tmp/ptouch-gui-$UID.sock`).
//! - Never exposes any auto-print command: humans always review and click Print.

use std::path::PathBuf;
use std::sync::mpsc;

use serde::{Deserialize, Serialize};

use ptouch_core::protocol::{CutMode, PrintQuality};

use crate::print_preview::MarginPreset;
use crate::state::AppState;
use crate::tracks::{LabelTrack, parse_project_toml, serialize_project_toml};

/// Requests sent by `ptouch-mcp` to a running `ptouch-gui` instance.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum IpcRequest {
    GetStatus,
    LoadProject {
        toml: String,
        #[serde(default)]
        append: bool,
        #[serde(default)]
        open_print_preview: bool,
    },
    SetPrintSettings {
        #[serde(default)]
        cut_mode: Option<String>,
        #[serde(default)]
        margin: Option<String>,
        #[serde(default)]
        copies: Option<u16>,
        #[serde(default)]
        high_res_180x360: Option<bool>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrackSummary {
    pub index: usize,
    pub name: String,
    pub element_count: usize,
    pub manual_width_mm: Option<f64>,
    pub display_width_mm: f32,
    pub custom_margins: bool,
    pub margin_left_mm: f64,
    pub margin_right_mm: f64,
    pub joined_with_next: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuiStatusSnapshot {
    pub gui_running: bool,
    pub printer_connected: bool,
    pub printer_model: Option<String>,
    pub media_width_mm: u8,
    pub media_type: Option<String>,
    pub tape_width_px: u32,
    pub dpi: u16,
    pub high_res_180x360: bool,
    pub quality_modes: bool,
    pub cut_mode: String,
    pub margin_preset: String,
    pub copies: u16,
    pub font_name: String,
    pub calibration_enabled: bool,
    pub calibration_name: String,
    pub calibration_offset_mm: f64,
    pub active_track: usize,
    pub tracks: Vec<TrackSummary>,
    pub project_toml: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum IpcResponse {
    Ok {
        message: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        data: Option<serde_json::Value>,
    },
    Error {
        error: String,
    },
}

pub struct PendingIpc {
    pub request: IpcRequest,
    pub reply_tx: mpsc::Sender<IpcResponse>,
}

/// Per-user Unix domain socket path for live `ptouch-gui` IPC.
pub fn socket_path() -> PathBuf {
    if let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR").filter(|v| !v.is_empty()) {
        return PathBuf::from(dir).join("ptouch-gui.sock");
    }
    #[cfg(unix)]
    let uid = {
        use std::os::unix::fs::MetadataExt;
        std::fs::metadata("/proc/self")
            .map(|m| m.uid())
            .unwrap_or(0)
    };
    #[cfg(not(unix))]
    let uid = 0u32;
    std::env::temp_dir().join(format!("ptouch-gui-{uid}.sock"))
}

/// Handle holding the live IPC receiver and cleaning up the socket file on drop.
pub struct IpcBridge {
    pub rx: mpsc::Receiver<PendingIpc>,
    #[cfg(unix)]
    sock_path: PathBuf,
}

#[cfg(unix)]
impl Drop for IpcBridge {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.sock_path);
    }
}

impl IpcBridge {
    #[cfg(unix)]
    pub fn start(ctx: egui::Context) -> Option<Self> {
        use std::io::{BufRead, BufReader, Write};
        use std::os::unix::fs::PermissionsExt;
        use std::os::unix::net::UnixListener;

        let path = socket_path();
        if path.exists() {
            // If another live ptouch-gui is actively listening, don't steal its socket.
            if std::os::unix::net::UnixStream::connect(&path).is_ok() {
                log::info!("IPC socket {} already active; skipping bind", path.display());
                return None;
            }
            let _ = std::fs::remove_file(&path);
        }
        let listener = match UnixListener::bind(&path) {
            Ok(l) => l,
            Err(err) => {
                log::warn!("Cannot bind IPC socket {}: {err}", path.display());
                return None;
            }
        };
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
        let (tx, rx) = mpsc::channel::<PendingIpc>();

        let _ = std::thread::Builder::new()
            .name("ptouch-gui-ipc".into())
            .spawn(move || {
                for stream in listener.incoming() {
                    let Ok(mut stream) = stream else {
                        continue;
                    };
                    let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(5)));
                    let _ = stream.set_write_timeout(Some(std::time::Duration::from_secs(5)));
                    let mut line = String::new();
                    let read_ok = {
                        let mut reader = BufReader::new(&stream);
                        reader.read_line(&mut line).is_ok()
                    };
                    if !read_ok || line.trim().is_empty() {
                        continue;
                    }
                    let resp = match serde_json::from_str::<IpcRequest>(line.trim()) {
                        Ok(request) => {
                            let (reply_tx, reply_rx) = mpsc::channel();
                            if tx.send(PendingIpc { request, reply_tx }).is_err() {
                                break;
                            }
                            ctx.request_repaint();
                            reply_rx
                                .recv_timeout(std::time::Duration::from_secs(10))
                                .unwrap_or_else(|_| IpcResponse::Error {
                                    error: "ptouch-gui did not respond in time".into(),
                                })
                        }
                        Err(err) => IpcResponse::Error {
                            error: format!("Invalid IPC JSON request: {err}"),
                        },
                    };
                    if let Ok(mut encoded) = serde_json::to_string(&resp) {
                        encoded.push('\n');
                        let _ = stream.write_all(encoded.as_bytes());
                        let _ = stream.flush();
                    }
                }
            });

        log::info!("Live IPC bridge listening on {}", path.display());
        Some(Self { rx, sock_path: path })
    }

    #[cfg(not(unix))]
    pub fn start(_ctx: egui::Context) -> Option<Self> {
        None
    }
}

/// Apply one incoming IPC request directly to live [`AppState`].
pub fn handle_request(state: &mut AppState, request: IpcRequest) -> IpcResponse {
    match request {
        IpcRequest::GetStatus => {
            state.sync_active_track_out();
            let dpi = state.target_dpi();
            let tracks: Vec<TrackSummary> = state
                .tracks
                .iter()
                .enumerate()
                .map(|(i, t)| TrackSummary {
                    index: i,
                    name: t.name.clone(),
                    element_count: t.elements.len(),
                    manual_width_mm: t.manual_width_mm,
                    display_width_mm: t.display_width_mm(dpi),
                    custom_margins: t.custom_margins,
                    margin_left_mm: t.margin_left_mm,
                    margin_right_mm: t.margin_right_mm,
                    joined_with_next: t.joined_with_next,
                })
                .collect();
            let project_toml =
                serialize_project_toml(&state.document(), &state.tracks, state.active_track)
                    .unwrap_or_default();
            let snap = GuiStatusSnapshot {
                gui_running: true,
                printer_connected: state.printer_connected,
                printer_model: state.printer_model.clone(),
                media_width_mm: state.tape_width_mm,
                media_type: state
                    .preview_status
                    .as_ref()
                    .map(|s| s.media_type_name().to_string()),
                tape_width_px: state.tape_width_px,
                dpi: state.target_dpi(),
                high_res_180x360: state.is_high_res_180x360(),
                quality_modes: state.printer_quality_modes,
                cut_mode: cut_mode_key(state.print_preview.cut_mode).into(),
                margin_preset: margin_key(state.print_preview.margin).into(),
                copies: state.print_preview.copies,
                font_name: state.font_name.clone(),
                calibration_enabled: state.calibration_enabled,
                calibration_name: state.calibration.name.clone(),
                calibration_offset_mm: state.calibration.offset_mm,
                active_track: state.active_track,
                tracks,
                project_toml,
            };
            match serde_json::to_value(snap) {
                Ok(val) => IpcResponse::Ok {
                    message: "ok".into(),
                    data: Some(val),
                },
                Err(err) => IpcResponse::Error {
                    error: err.to_string(),
                },
            }
        }
        IpcRequest::LoadProject {
            toml,
            append,
            open_print_preview,
        } => {
            let loaded = match parse_project_toml(&toml) {
                Ok(p) => p,
                Err(err) => {
                    return IpcResponse::Error {
                        error: format!("Failed to parse project TOML: {err}"),
                    };
                }
            };
            state.sync_active_track_out();
            state
                .history
                .observe(state.document(), state.selected_element, false, false, 0.0);
            let mut next_id = state.tracks.iter().map(|t| t.id).max().unwrap_or(0) + 1;

            let new_tracks: Vec<LabelTrack> = loaded
                .tracks
                .into_iter()
                .map(|lt| {
                    let mut tr = LabelTrack::new(next_id, lt.name);
                    next_id += 1;
                    tr.manual_width_mm = lt.manual_width_mm;
                    tr.custom_margins = lt.custom_margins;
                    tr.equal_margins = lt.equal_margins;
                    tr.margin_left_mm = lt.margin_left_mm;
                    tr.margin_right_mm = lt.margin_right_mm;
                    tr.joined_with_next = lt.joined_with_next;
                    tr.flip_h = lt.flip_h;
                    tr.flip_v = lt.flip_v;
                    tr.elements = lt.elements;
                    tr.needs_rerender = true;
                    tr
                })
                .collect();

            let added_count = new_tracks.len();
            state.document_version = state.document_version.max(loaded.document.version);
            if append && !state.tracks.is_empty() {
                let first_added = state.tracks.len();
                state.tracks.extend(new_tracks);
                state.active_track = first_added;
            } else {
                // Only update tape width / DPI when not bound to a live connected printer.
                if !state.printer_connected {
                    state.tape_width_mm = loaded.document.tape_width_mm;
                    state.design_dpi = loaded.document.dpi;
                    state.update_tape_pixels();
                }
                if !loaded.document.font_name.is_empty() {
                    state.font_name = loaded.document.font_name;
                }
                state.tracks = new_tracks;
                state.active_track = loaded
                    .active_track
                    .min(state.tracks.len().saturating_sub(1));
            }
            state.sync_active_track_in();
            state.mark_all_tracks_dirty();
            state.print_preview.csv_batch = None;
            state.print_preview.needs_refresh = true;
            if open_print_preview {
                state.print_preview.open = true;
            }
            state.zoom_fit = true;
            state.mark_dirty();
            state.status_message = if append {
                format!("AI added {added_count} label(s) to workspace")
            } else {
                format!("AI loaded {added_count} label(s) into workspace")
            };
            IpcResponse::Ok {
                message: state.status_message.clone(),
                data: Some(serde_json::json!({
                    "track_count": state.tracks.len(),
                    "active_track": state.active_track,
                    "print_preview_open": state.print_preview.open,
                })),
            }
        }
        IpcRequest::SetPrintSettings {
            cut_mode,
            margin,
            copies,
            high_res_180x360,
        } => {
            if let Some(cm) = cut_mode {
                match cm.trim().to_ascii_lowercase().as_str() {
                    "half_cut_coil" | "half_cut" | "coil" => {
                        state.print_preview.cut_mode = CutMode::HalfCutCoil;
                    }
                    "full_cut_each" | "full_cut" | "each" => {
                        state.print_preview.cut_mode = CutMode::FullCutEach;
                    }
                    "continuous_strip" | "continuous" | "strip" => {
                        state.print_preview.cut_mode = CutMode::ContinuousStrip;
                    }
                    "no_cut" | "none" => {
                        state.print_preview.cut_mode = CutMode::NoCut;
                    }
                    other => {
                        return IpcResponse::Error {
                            error: format!("Unknown cut_mode '{other}'"),
                        };
                    }
                }
            }
            if let Some(m) = margin {
                match m.trim().to_ascii_lowercase().as_str() {
                    "tight" | "2mm" | "2.0mm" => state.print_preview.margin = MarginPreset::Tight,
                    "standard" | "default" | "3.4mm" => {
                        state.print_preview.margin = MarginPreset::Standard
                    }
                    "wide" | "5.1mm" => state.print_preview.margin = MarginPreset::Wide,
                    other => {
                        return IpcResponse::Error {
                            error: format!("Unknown margin '{other}'"),
                        };
                    }
                }
            }
            if let Some(c) = copies {
                state.print_preview.copies = c.clamp(1, 100);
            }
            if let Some(hr) = high_res_180x360
                && state.can_use_quality_modes()
                && state.target_dpi() == 180
            {
                let old_dpi = state.preview_render_dpi();
                state.print_quality = if hr {
                    PrintQuality::HighRes
                } else {
                    PrintQuality::Standard
                };
                state.rescale_zoom_for_dpi(old_dpi, state.preview_render_dpi());
                state.mark_all_tracks_dirty();
            }
            state.print_preview.needs_refresh = true;
            IpcResponse::Ok {
                message: "Updated print preview settings".into(),
                data: None,
            }
        }
    }
}

fn cut_mode_key(mode: CutMode) -> &'static str {
    match mode {
        CutMode::HalfCutCoil => "half_cut_coil",
        CutMode::FullCutEach => "full_cut_each",
        CutMode::ContinuousStrip => "continuous_strip",
        CutMode::NoCut => "no_cut",
    }
}

fn margin_key(m: MarginPreset) -> &'static str {
    match m {
        MarginPreset::Tight => "tight",
        MarginPreset::Standard => "standard",
        MarginPreset::Wide => "wide",
    }
}
