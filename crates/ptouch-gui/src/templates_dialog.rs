// SPDX-License-Identifier: GPL-3.0-or-later

//! Industry-standard printable label & identifier tag generator dialog for `ptouch-gui`.

use ptouch_render::barcode::BarcodeSymbology;
use ptouch_render::frame::FrameKind;
use ptouch_render::icons::VECTOR_ICONS;
use ptouch_render::templates::{
    LabelTemplate, PORT_PITCH_PRESETS, generate_template_tracks,
};

use crate::state::AppState;
use crate::tracks::LabelTrack;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TemplateTab {
    #[default]
    WifiQr,
    AssetTag,
    CableFlag,
    CableWrap,
    PortStrip,
    SafetyTag,
    ComponentBin,
    SerializedBatch,
}

impl TemplateTab {
    pub const ALL: &'static [Self] = &[
        Self::WifiQr,
        Self::AssetTag,
        Self::CableFlag,
        Self::CableWrap,
        Self::PortStrip,
        Self::SafetyTag,
        Self::ComponentBin,
        Self::SerializedBatch,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::WifiQr => "Wi-Fi QR Card",
            Self::AssetTag => "IT / Asset Tag",
            Self::CableFlag => "Cable Flag (TIA-606)",
            Self::CableWrap => "Cable Wrap (360°)",
            Self::PortStrip => "Patch Panel / DIN Strip",
            Self::SafetyTag => "Safety / ANSI Warning",
            Self::ComponentBin => "Parts / SMD Bin",
            Self::SerializedBatch => "Serialized Batch",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Self::WifiQr => "Scannable phone Wi-Fi QR code + readable SSID and password",
            Self::AssetTag => "Property / equipment tag with Code 128, Data Matrix, or QR",
            Self::CableFlag => "Fold-over wire tag with mirrored or A/B endpoints + fold guide",
            Self::CableWrap => "Repeated stacked ID lines readable 360° around a cable",
            Self::PortStrip => "Exact millimeter pitch strip for RJ45, Keystone, DIN rail, or terminal blocks",
            Self::SafetyTag => "ANSI Z535 / ISO 7010 hazard warning with vector icon and heavy border",
            Self::ComponentBin => "Value, spec/MPN, optional Data Matrix/QR SKU, and component icon",
            Self::SerializedBatch => "Auto-incrementing label sequence with optional matching barcodes",
        }
    }
}

#[derive(Debug, Clone)]
pub struct TemplatesDialogState {
    pub open: bool,
    pub tab: TemplateTab,
    pub append_tracks: bool,
    pub error: Option<String>,

    // Wi-Fi QR
    pub wifi_title: String,
    pub wifi_ssid: String,
    pub wifi_password: String,
    pub wifi_security: String,
    pub wifi_hidden: bool,
    pub wifi_show_password: bool,
    pub wifi_frame: Option<FrameKind>,

    // Asset Tag
    pub asset_header: String,
    pub asset_id: String,
    pub asset_subtitle: String,
    pub asset_symbology: BarcodeSymbology,
    pub asset_count: usize,
    pub asset_start: usize,
    pub asset_pad: usize,
    pub asset_frame: Option<FrameKind>,

    // Cable Flag
    pub flag_left: String,
    pub flag_right: String,
    pub flag_same_both_sides: bool,
    pub flag_wing_mm: f64,
    pub flag_gap_mm: f64,
    pub flag_fold_guide: bool,
    pub flag_frame: Option<FrameKind>,

    // Cable Wrap
    pub wrap_text: String,
    pub wrap_repeats: usize,
    pub wrap_width_mm: f64,
    pub wrap_dividers: bool,

    // Port Strip
    pub port_preset_idx: usize,
    pub port_pitch_mm: f64,
    pub port_count: usize,
    pub port_start: usize,
    pub port_pad: usize,
    pub port_prefix: String,
    pub port_suffix: String,
    pub port_custom_csv: String,
    pub port_dividers: bool,
    pub port_outer_frame: bool,

    // Safety Tag
    pub safety_signal: String,
    pub safety_message: String,
    pub safety_icon_id: String,
    pub safety_frame: Option<FrameKind>,

    // Component Bin
    pub bin_value: String,
    pub bin_details: String,
    pub bin_barcode: String,
    pub bin_symbology: BarcodeSymbology,
    pub bin_icon_id: String,
    pub bin_frame: Option<FrameKind>,

    // Serialized Batch
    pub ser_prefix: String,
    pub ser_suffix: String,
    pub ser_start: usize,
    pub ser_count: usize,
    pub ser_pad: usize,
    pub ser_subtitle: String,
    pub ser_include_barcode: bool,
    pub ser_symbology: BarcodeSymbology,
    pub ser_frame: Option<FrameKind>,
}

impl Default for TemplatesDialogState {
    fn default() -> Self {
        Self {
            open: false,
            tab: TemplateTab::WifiQr,
            append_tracks: true,
            error: None,

            wifi_title: "GUEST WI-FI".into(),
            wifi_ssid: "Workshop-Guest".into(),
            wifi_password: String::new(),
            wifi_security: "WPA".into(),
            wifi_hidden: false,
            wifi_show_password: true,
            wifi_frame: Some(FrameKind::Rounded),

            asset_header: "LAB PROPERTY".into(),
            asset_id: "ASSET-".into(),
            asset_subtitle: "DO NOT REMOVE".into(),
            asset_symbology: BarcodeSymbology::Code128,
            asset_count: 1,
            asset_start: 1,
            asset_pad: 4,
            asset_frame: Some(FrameKind::ThickThin),

            flag_left: "SW1-P14\nVLAN 20".into(),
            flag_right: "RACK2-U04\nETH0".into(),
            flag_same_both_sides: true,
            flag_wing_mm: 28.0,
            flag_gap_mm: 8.0,
            flag_fold_guide: true,
            flag_frame: Some(FrameKind::Simple),

            wrap_text: "CAT6A-SW1-P14".into(),
            wrap_repeats: 4,
            wrap_width_mm: 36.0,
            wrap_dividers: true,

            port_preset_idx: 0,
            port_pitch_mm: PORT_PITCH_PRESETS[0].pitch_mm,
            port_count: PORT_PITCH_PRESETS[0].default_count,
            port_start: 1,
            port_pad: 2,
            port_prefix: PORT_PITCH_PRESETS[0].default_prefix.into(),
            port_suffix: String::new(),
            port_custom_csv: String::new(),
            port_dividers: true,
            port_outer_frame: true,

            safety_signal: "WARNING".into(),
            safety_message: "HIGH VOLTAGE 240V AC\nDISCONNECT BEFORE SERVICE".into(),
            safety_icon_id: "warn_high_voltage".into(),
            safety_frame: Some(FrameKind::ThickThin),

            bin_value: "10kΩ 1% 0603".into(),
            bin_details: "1/10W • RC0603FR-0710KL".into(),
            bin_barcode: "C25804".into(),
            bin_symbology: BarcodeSymbology::DataMatrix,
            bin_icon_id: "elec_resistor".into(),
            bin_frame: Some(FrameKind::Simple),

            ser_prefix: "SRV-".into(),
            ser_suffix: String::new(),
            ser_start: 1,
            ser_count: 5,
            ser_pad: 3,
            ser_subtitle: "RACK A".into(),
            ser_include_barcode: true,
            ser_symbology: BarcodeSymbology::Code128,
            ser_frame: Some(FrameKind::Simple),
        }
    }
}

fn frame_kind_key(kind: Option<FrameKind>) -> Option<String> {
    kind.map(|k| match k {
        FrameKind::Simple => "simple",
        FrameKind::Double => "double",
        FrameKind::ThickThin => "thick_thin",
        FrameKind::Rounded => "rounded",
        FrameKind::Chamfered => "chamfered",
        FrameKind::Notched => "notched",
        FrameKind::Brackets => "brackets",
        FrameKind::Stitched => "stitched",
        FrameKind::CornerStars => "corner_stars",
        FrameKind::CornerDiamonds => "corner_diamonds",
        FrameKind::CornerScrolls => "corner_scrolls",
        FrameKind::PearlBorder => "pearl_border",
        FrameKind::Scalloped => "scalloped",
        FrameKind::Badge => "badge",
    }
    .to_string())
}

fn symbology_key(sym: BarcodeSymbology) -> String {
    match sym {
        BarcodeSymbology::QrCode => "qr_code",
        BarcodeSymbology::DataMatrix => "data_matrix",
        BarcodeSymbology::Code128 => "code128",
        BarcodeSymbology::Code39 => "code39",
        BarcodeSymbology::Code93 => "code93",
        BarcodeSymbology::Ean13 => "ean13",
        BarcodeSymbology::Ean8 => "ean8",
        BarcodeSymbology::UpcA => "upc_a",
        BarcodeSymbology::Itf => "itf",
        BarcodeSymbology::Codabar => "codabar",
    }
    .to_string()
}

fn frame_selector(ui: &mut egui::Ui, id: &str, value: &mut Option<FrameKind>) {
    let selected = value.map(FrameKind::label).unwrap_or("None");
    egui::ComboBox::from_id_salt(id)
        .selected_text(selected)
        .show_ui(ui, |ui| {
            ui.selectable_value(value, None, "None");
            ui.separator();
            for &k in FrameKind::GEOMETRIC {
                ui.selectable_value(value, Some(k), k.label());
            }
            ui.separator();
            for &k in FrameKind::DECORATIVE {
                ui.selectable_value(value, Some(k), k.label());
            }
        });
}

fn symbology_selector(ui: &mut egui::Ui, id: &str, value: &mut BarcodeSymbology) {
    egui::ComboBox::from_id_salt(id)
        .selected_text(value.label())
        .show_ui(ui, |ui| {
            ui.weak("2D Matrix");
            for &sym in BarcodeSymbology::TWO_D {
                ui.selectable_value(value, sym, sym.label());
            }
            ui.separator();
            ui.weak("1D Linear");
            for &sym in BarcodeSymbology::ONE_D {
                ui.selectable_value(value, sym, sym.label());
            }
        });
}

fn icon_selector(ui: &mut egui::Ui, id: &str, icon_id: &mut String) {
    let current = VECTOR_ICONS
        .iter()
        .find(|i| i.id == icon_id.as_str())
        .map(|i| i.name)
        .unwrap_or("None");
    egui::ComboBox::from_id_salt(id)
        .selected_text(current)
        .show_ui(ui, |ui| {
            if ui.selectable_label(icon_id.is_empty(), "None").clicked() {
                icon_id.clear();
            }
            ui.separator();
            for icon in VECTOR_ICONS {
                if ui
                    .selectable_label(icon_id == icon.id, format!("{} ({})", icon.name, icon.category.label()))
                    .clicked()
                {
                    *icon_id = icon.id.to_string();
                }
            }
        });
}

impl TemplatesDialogState {
    fn build_template(&self, font_name: &str) -> LabelTemplate {
        let font = font_name.to_string();
        match self.tab {
            TemplateTab::WifiQr => LabelTemplate::WifiQr {
                ssid: self.wifi_ssid.clone(),
                password: self.wifi_password.clone(),
                security: self.wifi_security.clone(),
                hidden: self.wifi_hidden,
                title: (!self.wifi_title.trim().is_empty()).then(|| self.wifi_title.clone()),
                show_password: self.wifi_show_password,
                frame: Some(frame_kind_key(self.wifi_frame).unwrap_or_else(|| "none".into())),
                font_name: font,
            },
            TemplateTab::AssetTag => LabelTemplate::AssetTag {
                header: (!self.asset_header.trim().is_empty()).then(|| self.asset_header.clone()),
                asset_id: if self.asset_count == 1 && self.asset_id.ends_with('-') {
                    format!("{}{:0width$}", self.asset_id, self.asset_start, width = self.asset_pad)
                } else {
                    self.asset_id.clone()
                },
                subtitle: (!self.asset_subtitle.trim().is_empty())
                    .then(|| self.asset_subtitle.clone()),
                symbology: Some(symbology_key(self.asset_symbology)),
                frame: Some(frame_kind_key(self.asset_frame).unwrap_or_else(|| "none".into())),
                count: self.asset_count,
                start: self.asset_start,
                pad_digits: self.asset_pad,
                font_name: font,
            },
            TemplateTab::CableFlag => LabelTemplate::CableFlag {
                left_text: self.flag_left.clone(),
                right_text: if self.flag_same_both_sides {
                    None
                } else {
                    Some(self.flag_right.clone())
                },
                wing_width_mm: self.flag_wing_mm,
                tail_gap_mm: self.flag_gap_mm,
                fold_guide: self.flag_fold_guide,
                frame: Some(frame_kind_key(self.flag_frame).unwrap_or_else(|| "none".into())),
                font_name: font,
            },
            TemplateTab::CableWrap => LabelTemplate::CableWrap {
                text: self.wrap_text.clone(),
                repeats: self.wrap_repeats,
                width_mm: self.wrap_width_mm,
                dividers: self.wrap_dividers,
                font_name: font,
            },
            TemplateTab::PortStrip => {
                let custom_labels: Vec<String> = self
                    .port_custom_csv
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
                LabelTemplate::PortStrip {
                    preset: PORT_PITCH_PRESETS
                        .get(self.port_preset_idx)
                        .map(|p| p.id.to_string()),
                    pitch_mm: Some(self.port_pitch_mm),
                    count: self.port_count,
                    start: self.port_start,
                    pad_digits: self.port_pad,
                    prefix: self.port_prefix.clone(),
                    suffix: self.port_suffix.clone(),
                    custom_labels,
                    dividers: self.port_dividers,
                    outer_frame: self.port_outer_frame,
                    font_name: font,
                }
            }
            TemplateTab::SafetyTag => LabelTemplate::SafetyTag {
                signal_word: self.safety_signal.clone(),
                message: self.safety_message.clone(),
                icon_id: (!self.safety_icon_id.trim().is_empty())
                    .then(|| self.safety_icon_id.clone()),
                frame: Some(frame_kind_key(self.safety_frame).unwrap_or_else(|| "none".into())),
                font_name: font,
            },
            TemplateTab::ComponentBin => LabelTemplate::ComponentBin {
                value: self.bin_value.clone(),
                details: (!self.bin_details.trim().is_empty()).then(|| self.bin_details.clone()),
                barcode_data: (!self.bin_barcode.trim().is_empty())
                    .then(|| self.bin_barcode.clone()),
                symbology: Some(symbology_key(self.bin_symbology)),
                icon_id: (!self.bin_icon_id.trim().is_empty()).then(|| self.bin_icon_id.clone()),
                frame: Some(frame_kind_key(self.bin_frame).unwrap_or_else(|| "none".into())),
                font_name: font,
            },
            TemplateTab::SerializedBatch => LabelTemplate::SerializedBatch {
                prefix: self.ser_prefix.clone(),
                suffix: self.ser_suffix.clone(),
                start: self.ser_start,
                count: self.ser_count,
                pad_digits: self.ser_pad,
                subtitle: (!self.ser_subtitle.trim().is_empty()).then(|| self.ser_subtitle.clone()),
                symbology: self
                    .ser_include_barcode
                    .then(|| symbology_key(self.ser_symbology)),
                icon_id: None,
                frame: frame_kind_key(self.ser_frame),
                uniform_width_mm: None,
                font_name: font,
            },
        }
    }
}

pub fn show_templates_dialog(ctx: &egui::Context, state: &mut AppState) {
    if !state.templates_dialog.open {
        return;
    }

    let mut open = state.templates_dialog.open;
    let mut close_clicked = false;
    let mut generate_clicked = false;
    let tape_mm = state.tape_width_mm;
    let dpi = state.target_dpi();

    egui::Window::new("Industry Label & Tag Templates")
        .open(&mut open)
        .default_size([660.0, 440.0])
        .min_size([540.0, 360.0])
        .resizable(true)
        .collapsible(false)
        .show(ctx, |ui| {
            let dlg = &mut state.templates_dialog;
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "Designing for {tape_mm} mm tape ({dpi} DPI)"
                    ))
                    .small()
                    .color(crate::theme::TEXT_SECONDARY),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.checkbox(&mut dlg.append_tracks, "Append below existing labels")
                        .on_hover_text("Checked: adds new label track(s) below your current stack. Unchecked: replaces current tracks (Ctrl+Z to undo).");
                });
            });
            ui.separator();

            ui.columns(2, |cols| {
                // Left rail: template categories
                cols[0].set_max_width(210.0);
                cols[0].vertical(|ui| {
                    for &tab in TemplateTab::ALL {
                        let selected = dlg.tab == tab;
                        let resp = ui.add_sized(
                            [ui.available_width().min(195.0), 30.0],
                            egui::Button::selectable(selected, tab.label()),
                        );
                        if resp.clicked() {
                            dlg.tab = tab;
                            dlg.error = None;
                        }
                    }
                });

                // Right pane: parameters for the selected template
                cols[1].vertical(|ui| {
                    ui.heading(dlg.tab.label());
                    ui.label(
                        egui::RichText::new(dlg.tab.subtitle())
                            .small()
                            .color(crate::theme::TEXT_SECONDARY),
                    );
                    ui.add_space(8.0);

                    egui::ScrollArea::vertical()
                        .max_height(265.0)
                        .show(ui, |ui| match dlg.tab {
                            TemplateTab::WifiQr => {
                                egui::Grid::new("tpl_wifi_grid").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                                    ui.label("Header title:");
                                    ui.text_edit_singleline(&mut dlg.wifi_title);
                                    ui.end_row();
                                    ui.label("Network SSID:");
                                    ui.text_edit_singleline(&mut dlg.wifi_ssid);
                                    ui.end_row();
                                    ui.label("Password:");
                                    ui.text_edit_singleline(&mut dlg.wifi_password);
                                    ui.end_row();
                                    ui.label("Security:");
                                    egui::ComboBox::from_id_salt("tpl_wifi_sec")
                                        .selected_text(&dlg.wifi_security)
                                        .show_ui(ui, |ui| {
                                            for sec in ["WPA", "WEP", "nopass"] {
                                                ui.selectable_value(&mut dlg.wifi_security, sec.into(), sec);
                                            }
                                        });
                                    ui.end_row();
                                    ui.label("Outer frame:");
                                    frame_selector(ui, "tpl_wifi_frame", &mut dlg.wifi_frame);
                                    ui.end_row();
                                });
                                ui.horizontal(|ui| {
                                    ui.checkbox(&mut dlg.wifi_show_password, "Print password text");
                                    ui.checkbox(&mut dlg.wifi_hidden, "Hidden SSID");
                                });
                            }
                            TemplateTab::AssetTag => {
                                egui::Grid::new("tpl_asset_grid").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                                    ui.label("Header:");
                                    ui.text_edit_singleline(&mut dlg.asset_header);
                                    ui.end_row();
                                    ui.label("Asset ID / Prefix:");
                                    ui.text_edit_singleline(&mut dlg.asset_id);
                                    ui.end_row();
                                    ui.label("Subtitle:");
                                    ui.text_edit_singleline(&mut dlg.asset_subtitle);
                                    ui.end_row();
                                    ui.label("Barcode / 2D:");
                                    symbology_selector(ui, "tpl_asset_sym", &mut dlg.asset_symbology);
                                    ui.end_row();
                                    ui.label("Count / Start:");
                                    ui.horizontal(|ui| {
                                        ui.add(egui::DragValue::new(&mut dlg.asset_count).range(1..=50).prefix("×"));
                                        ui.add(egui::DragValue::new(&mut dlg.asset_start).range(0..=99999).prefix("start "));
                                        ui.add(egui::DragValue::new(&mut dlg.asset_pad).range(1..=6).prefix("pad "));
                                    });
                                    ui.end_row();
                                    ui.label("Outer frame:");
                                    frame_selector(ui, "tpl_asset_frame", &mut dlg.asset_frame);
                                    ui.end_row();
                                });
                            }
                            TemplateTab::CableFlag => {
                                egui::Grid::new("tpl_flag_grid").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                                    ui.label("Left wing text:");
                                    ui.add(egui::TextEdit::multiline(&mut dlg.flag_left).desired_rows(2));
                                    ui.end_row();
                                    ui.label("Right wing:");
                                    ui.checkbox(&mut dlg.flag_same_both_sides, "Duplicate left text on both faces");
                                    ui.end_row();
                                    if !dlg.flag_same_both_sides {
                                        ui.label("Right wing text:");
                                        ui.add(egui::TextEdit::multiline(&mut dlg.flag_right).desired_rows(2));
                                        ui.end_row();
                                    }
                                    ui.label("Wing / Fold gap:");
                                    ui.horizontal(|ui| {
                                        ui.add(egui::DragValue::new(&mut dlg.flag_wing_mm).range(12.0..=80.0).speed(0.5).suffix(" mm wing"));
                                        ui.add(egui::DragValue::new(&mut dlg.flag_gap_mm).range(3.0..=40.0).speed(0.5).suffix(" mm gap"));
                                    });
                                    ui.end_row();
                                    ui.label("Outer frame:");
                                    frame_selector(ui, "tpl_flag_frame", &mut dlg.flag_frame);
                                    ui.end_row();
                                });
                                ui.checkbox(&mut dlg.flag_fold_guide, "Print dashed center fold guide");
                            }
                            TemplateTab::CableWrap => {
                                egui::Grid::new("tpl_wrap_grid").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                                    ui.label("Cable ID:");
                                    ui.text_edit_singleline(&mut dlg.wrap_text);
                                    ui.end_row();
                                    ui.label("Stacked rows:");
                                    ui.add(egui::DragValue::new(&mut dlg.wrap_repeats).range(2..=6).suffix(" lines"));
                                    ui.end_row();
                                    ui.label("Wrap width:");
                                    ui.add(egui::DragValue::new(&mut dlg.wrap_width_mm).range(16.0..=120.0).speed(0.5).suffix(" mm"));
                                    ui.end_row();
                                });
                                ui.checkbox(&mut dlg.wrap_dividers, "Print hairline dividers between rows");
                            }
                            TemplateTab::PortStrip => {
                                egui::Grid::new("tpl_port_grid").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                                    ui.label("Standard pitch:");
                                    egui::ComboBox::from_id_salt("tpl_port_preset")
                                        .selected_text(PORT_PITCH_PRESETS[dlg.port_preset_idx].label)
                                        .show_ui(ui, |ui| {
                                            for (idx, p) in PORT_PITCH_PRESETS.iter().enumerate() {
                                                if ui.selectable_label(dlg.port_preset_idx == idx, p.label).clicked() {
                                                    dlg.port_preset_idx = idx;
                                                    dlg.port_pitch_mm = p.pitch_mm;
                                                    dlg.port_prefix = p.default_prefix.into();
                                                    dlg.port_count = p.default_count;
                                                }
                                            }
                                        });
                                    ui.end_row();
                                    ui.label("Exact pitch / count:");
                                    ui.horizontal(|ui| {
                                        ui.add(egui::DragValue::new(&mut dlg.port_pitch_mm).range(4.0..=50.0).speed(0.1).suffix(" mm"));
                                        ui.add(egui::DragValue::new(&mut dlg.port_count).range(1..=48).prefix("×"));
                                    });
                                    ui.end_row();
                                    ui.label("Prefix / Start / Pad:");
                                    ui.horizontal(|ui| {
                                        ui.add(egui::TextEdit::singleline(&mut dlg.port_prefix).desired_width(55.0));
                                        ui.add(egui::DragValue::new(&mut dlg.port_start).range(0..=999).prefix("from "));
                                        ui.add(egui::DragValue::new(&mut dlg.port_pad).range(0..=4).prefix("pad "));
                                    });
                                    ui.end_row();
                                    ui.label("Custom CSV (opt.):");
                                    ui.add(egui::TextEdit::singleline(&mut dlg.port_custom_csv).hint_text("e.g. WAN, LAN1, AP, NAS"));
                                    ui.end_row();
                                });
                                ui.horizontal(|ui| {
                                    ui.checkbox(&mut dlg.port_dividers, "Port dividers");
                                    ui.checkbox(&mut dlg.port_outer_frame, "Outer border");
                                });
                                ui.small(format!(
                                    "Total physical strip length: {:.1} mm",
                                    dlg.port_pitch_mm * (dlg.port_count as f64)
                                ));
                            }
                            TemplateTab::SafetyTag => {
                                egui::Grid::new("tpl_safety_grid").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                                    ui.label("Signal word:");
                                    egui::ComboBox::from_id_salt("tpl_safety_sig")
                                        .selected_text(&dlg.safety_signal)
                                        .show_ui(ui, |ui| {
                                            for w in ["DANGER", "WARNING", "CAUTION", "NOTICE", "LOCKOUT"] {
                                                ui.selectable_value(&mut dlg.safety_signal, w.into(), w);
                                            }
                                        });
                                    ui.end_row();
                                    ui.label("Hazard message:");
                                    ui.add(egui::TextEdit::multiline(&mut dlg.safety_message).desired_rows(2));
                                    ui.end_row();
                                    ui.label("Warning icon:");
                                    icon_selector(ui, "tpl_safety_icon", &mut dlg.safety_icon_id);
                                    ui.end_row();
                                    ui.label("Outer frame:");
                                    frame_selector(ui, "tpl_safety_frame", &mut dlg.safety_frame);
                                    ui.end_row();
                                });
                            }
                            TemplateTab::ComponentBin => {
                                egui::Grid::new("tpl_bin_grid").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                                    ui.label("Primary value:");
                                    ui.text_edit_singleline(&mut dlg.bin_value);
                                    ui.end_row();
                                    ui.label("Specs / MPN:");
                                    ui.text_edit_singleline(&mut dlg.bin_details);
                                    ui.end_row();
                                    ui.label("SKU / URL barcode:");
                                    ui.text_edit_singleline(&mut dlg.bin_barcode);
                                    ui.end_row();
                                    ui.label("Barcode type:");
                                    symbology_selector(ui, "tpl_bin_sym", &mut dlg.bin_symbology);
                                    ui.end_row();
                                    ui.label("Icon:");
                                    icon_selector(ui, "tpl_bin_icon", &mut dlg.bin_icon_id);
                                    ui.end_row();
                                    ui.label("Outer frame:");
                                    frame_selector(ui, "tpl_bin_frame", &mut dlg.bin_frame);
                                    ui.end_row();
                                });
                            }
                            TemplateTab::SerializedBatch => {
                                egui::Grid::new("tpl_ser_grid").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                                    ui.label("Prefix / Suffix:");
                                    ui.horizontal(|ui| {
                                        ui.add(egui::TextEdit::singleline(&mut dlg.ser_prefix).desired_width(80.0));
                                        ui.add(egui::TextEdit::singleline(&mut dlg.ser_suffix).desired_width(60.0).hint_text("suffix"));
                                    });
                                    ui.end_row();
                                    ui.label("Start / Count / Pad:");
                                    ui.horizontal(|ui| {
                                        ui.add(egui::DragValue::new(&mut dlg.ser_start).range(0..=99999).prefix("from "));
                                        ui.add(egui::DragValue::new(&mut dlg.ser_count).range(1..=50).prefix("×"));
                                        ui.add(egui::DragValue::new(&mut dlg.ser_pad).range(1..=6).prefix("pad "));
                                    });
                                    ui.end_row();
                                    ui.label("Subtitle (opt.):");
                                    ui.text_edit_singleline(&mut dlg.ser_subtitle);
                                    ui.end_row();
                                    ui.label("Matching barcode:");
                                    ui.horizontal(|ui| {
                                        ui.checkbox(&mut dlg.ser_include_barcode, "");
                                        if dlg.ser_include_barcode {
                                            symbology_selector(ui, "tpl_ser_sym", &mut dlg.ser_symbology);
                                        }
                                    });
                                    ui.end_row();
                                    ui.label("Outer frame:");
                                    frame_selector(ui, "tpl_ser_frame", &mut dlg.ser_frame);
                                    ui.end_row();
                                });
                            }
                        });

                    if let Some(err) = &dlg.error {
                        ui.add_space(4.0);
                        ui.colored_label(ui.visuals().error_fg_color, err);
                    }
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        let btn = egui::Button::new(
                            egui::RichText::new("Generate Label(s)")
                                .strong()
                                .color(egui::Color32::WHITE),
                        )
                        .fill(crate::theme::ACCENT);
                        if ui.add(btn).clicked() {
                            generate_clicked = true;
                        }
                        if ui.button("Close").clicked() {
                            close_clicked = true;
                        }
                    });
                });
            });
        });

    state.templates_dialog.open = open && !close_clicked;

    if generate_clicked {
        let tpl = state.templates_dialog.build_template(&state.font_name);
        match generate_template_tracks(&tpl, state.tape_width_mm, state.target_dpi()) {
            Ok(generated) => {
                state.sync_active_track_out();
                state.history.observe(
                    state.document(),
                    state.selected_element,
                    false,
                    false,
                    0.0,
                );
                let mut next_id = state.tracks.iter().map(|t| t.id).max().unwrap_or(0) + 1;
                let new_tracks: Vec<LabelTrack> = generated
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
                let count = new_tracks.len();
                state.document_version = state
                    .document_version
                    .max(ptouch_render::document::DOCUMENT_VERSION);
                let should_replace = !state.templates_dialog.append_tracks
                    || (state.tracks.len() == 1 && state.tracks[0].elements.is_empty());
                if should_replace {
                    state.tracks = new_tracks;
                    state.active_track = 0;
                } else {
                    let first = state.tracks.len();
                    state.tracks.extend(new_tracks);
                    state.active_track = first;
                }
                state.sync_active_track_in();
                state.mark_all_tracks_dirty();
                state.print_preview.needs_refresh = true;
                state.zoom_fit = true;
                state.mark_dirty();
                state.templates_dialog.error = None;
                state.templates_dialog.open = false;
                state.status_message = format!("Generated {count} template label(s)");
            }
            Err(err) => {
                state.templates_dialog.error = Some(err);
            }
        }
    }
}
