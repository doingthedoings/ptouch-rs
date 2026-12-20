// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 Huang Rui <vowstar@gmail.com>

//! Lazy GPU-cached live font preview swatches for font pickers.
//!
//! Renders `"AaBb 123"` using `ptouch_render::text::TextRenderer` (the exact
//! same cosmic-text engine used on the thermal label) only for rows visible in
//! the dropdown viewport, caching textures across frames so scrolling stays fast.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use ptouch_render::text::{TextAlign, TextRenderer};

const PREVIEW_SAMPLE: &str = "AaBb 123";
const PREVIEW_HEIGHT_PX: u32 = 22;
const PREVIEW_FONT_SIZE: f32 = 16.0;
const MAX_CACHED_TEXTURES: usize = 160;
const MAX_RENDERS_PER_FRAME: usize = 8;

#[derive(Default)]
struct FontPreviewCache {
    textures: HashMap<String, Option<egui::TextureHandle>>,
    renderer: Option<TextRenderer>,
}

fn cache_for(ctx: &egui::Context) -> Arc<Mutex<FontPreviewCache>> {
    let id = egui::Id::new("ptouch_font_preview_cache");
    ctx.data_mut(|d| {
        d.get_temp_mut_or_insert_with(id, || Arc::new(Mutex::new(FontPreviewCache::default())))
            .clone()
    })
}

fn get_or_render_preview(
    ctx: &egui::Context,
    font_name: &str,
    budget: &mut usize,
) -> Option<egui::TextureHandle> {
    let arc = cache_for(ctx);
    let mut guard = arc.lock().ok()?;
    if let Some(existing) = guard.textures.get(font_name) {
        return existing.clone();
    }
    if *budget == 0 {
        ctx.request_repaint();
        return None;
    }
    *budget -= 1;

    if guard.textures.len() >= MAX_CACHED_TEXTURES {
        guard.textures.clear();
    }
    let renderer = guard.renderer.get_or_insert_with(TextRenderer::new);
    let handle = match renderer.render_text(
        &[PREVIEW_SAMPLE],
        PREVIEW_HEIGHT_PX,
        font_name,
        Some(PREVIEW_FONT_SIZE),
        1,
        TextAlign::Left,
    ) {
        Ok(bm) => {
            let w = bm.width().clamp(1, 140) as usize;
            let h = bm.height().clamp(1, PREVIEW_HEIGHT_PX) as usize;
            let mut rgba = vec![0u8; w * h * 4];
            for y in 0..h {
                for x in 0..w {
                    if bm.get_pixel(x as u32, y as u32) {
                        let off = (y * w + x) * 4;
                        rgba[off] = 0xe9;
                        rgba[off + 1] = 0xeb;
                        rgba[off + 2] = 0xf1;
                        rgba[off + 3] = 0xff;
                    }
                }
            }
            let img = egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba);
            Some(ctx.load_texture(
                format!("font_prev_{font_name}"),
                img,
                egui::TextureOptions::LINEAR,
            ))
        }
        Err(_) => None,
    };
    guard.textures.insert(font_name.to_string(), handle.clone());
    handle
}

/// Show a searchable, virtualized font list with live rendered `"AaBb 123"`
/// previews for each visible font family.
///
/// Returns `Some(Some(font))` when a font is chosen, `Some(None)` when the
/// optional `"Inherit label font"` entry is chosen, or `None` if unchanged.
pub fn show_font_list(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    fonts: &[String],
    current: Option<&str>,
    query: &str,
    allow_inherit: bool,
) -> Option<Option<String>> {
    let q = query.trim().to_lowercase();
    let filtered: Vec<&String> = fonts
        .iter()
        .filter(|f| q.is_empty() || f.to_lowercase().contains(&q))
        .collect();

    let mut chosen: Option<Option<String>> = None;
    if allow_inherit
        && ui
            .selectable_label(current.is_none(), "Inherit label font")
            .on_hover_text("Use the label's default font family for this text")
            .clicked()
    {
        chosen = Some(None);
    }

    if filtered.is_empty() {
        ui.label(
            egui::RichText::new("No matching fonts")
                .small()
                .color(crate::theme::TEXT_MUTED),
        );
        return chosen;
    }

    let row_height = 28.0_f32;
    let mut render_budget = MAX_RENDERS_PER_FRAME;
    let ctx = ui.ctx().clone();

    egui::ScrollArea::vertical()
        .id_salt(id_salt)
        .max_height(260.0)
        .show_rows(ui, row_height, filtered.len(), |ui, range| {
            ui.set_min_width(270.0);
            for idx in range {
                let font = filtered[idx];
                let selected = current == Some(font.as_str());
                let (rect, response) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width().max(260.0), row_height),
                    egui::Sense::click(),
                );
                let fill = if selected {
                    crate::theme::ACCENT
                } else if response.hovered() {
                    crate::theme::FIELD_BG_HOVER
                } else {
                    egui::Color32::TRANSPARENT
                };
                ui.painter()
                    .rect_filled(rect, egui::CornerRadius::same(4), fill);

                let text_color = if selected {
                    egui::Color32::WHITE
                } else {
                    crate::theme::TEXT_PRIMARY
                };
                // Left half: family name (clipped cleanly).
                let name_rect = egui::Rect::from_min_max(
                    egui::pos2(rect.left() + 6.0, rect.top()),
                    egui::pos2((rect.right() - 108.0).max(rect.left() + 80.0), rect.bottom()),
                );
                let name_painter = ui.painter().with_clip_rect(name_rect);
                name_painter.text(
                    egui::pos2(name_rect.left(), name_rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    font,
                    egui::FontId::proportional(12.5),
                    text_color,
                );

                // Right half: actual rendered font sample swatch!
                let sample_box = egui::Rect::from_min_max(
                    egui::pos2((rect.right() - 102.0).max(name_rect.right() + 4.0), rect.top() + 3.0),
                    egui::pos2(rect.right() - 6.0, rect.bottom() - 3.0),
                );
                if let Some(tex) = get_or_render_preview(&ctx, font, &mut render_budget) {
                    let [tw, th] = tex.size();
                    let scale = (sample_box.width() / tw as f32)
                        .min(sample_box.height() / th as f32)
                        .min(1.0);
                    let draw_size = egui::vec2(tw as f32 * scale, th as f32 * scale);
                    let draw_rect = egui::Rect::from_min_size(
                        egui::pos2(
                            sample_box.right() - draw_size.x,
                            sample_box.center().y - draw_size.y * 0.5,
                        ),
                        draw_size,
                    );
                    ui.painter().image(
                        tex.id(),
                        draw_rect,
                        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                        egui::Color32::WHITE,
                    );
                } else {
                    ui.painter().text(
                        egui::pos2(sample_box.right(), sample_box.center().y),
                        egui::Align2::RIGHT_CENTER,
                        PREVIEW_SAMPLE,
                        egui::FontId::proportional(11.0),
                        crate::theme::TEXT_MUTED,
                    );
                }

                if response.on_hover_text(font).clicked() {
                    chosen = Some(Some(font.clone()));
                }
            }
        });

    chosen
}
