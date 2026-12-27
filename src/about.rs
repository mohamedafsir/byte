//! The About page: who made Byte, links, updates and the license, with the live Byte in it,
//! cards that light up under the mouse and a waving flag. Also the look (colors and font)
//! shared by the whole Settings window.

use eframe::egui::{
    self, Align2, Color32, FontFamily, FontId, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, Role, pos2, vec2,
};
use egui::emath::{TSTransform, easing::cubic_out};
use egui::epaint::Vertex;
use sysinfo::System;

use crate::{AUTHOR_EMAIL, AUTHOR_GITHUB, AUTHOR_NAME, Pet, fmt_bytes, fmt_duration, heart, install, update, win};

/// The maker's other pages: (name, icon, link). A row only shows once its link is filled in.
const SOCIALS: [(&str, Icon, &str); 3] = [
    ("Telegram", Icon::Plane, "https://t.me/stardust0403"),
    ("LinkedIn", Icon::Briefcase, "https://www.linkedin.com/in/mohamedafsir/"),
    ("Instagram", Icon::Camera, "https://www.instagram.com/afsir/"),
];

const WINDOW: Color32 = Color32::from_rgb(31, 31, 31);
pub const CARD: Color32 = Color32::from_rgb(39, 39, 39);
pub const CARD_EDGE: Color32 = Color32::from_rgb(45, 45, 45);
pub const LINE: Color32 = Color32::from_rgb(52, 52, 52);
pub const BUTTON: Color32 = Color32::from_rgb(53, 53, 53);
const SELECTED: Color32 = Color32::from_rgb(48, 48, 48);
pub const TEXT: Color32 = Color32::from_rgb(245, 245, 245);
pub const DIM: Color32 = Color32::from_rgb(165, 165, 168);
pub const ACCENT: Color32 = Color32::from_rgb(76, 194, 255);
pub const ON_ACCENT: Color32 = Color32::from_rgb(0, 40, 62);
const LINK: Color32 = Color32::from_rgb(112, 190, 232);
const LOVE: Color32 = Color32::from_rgb(255, 84, 104);

/// How long hover effects take.
pub const HOVER_TIME: f32 = 0.2;
/// Below this width the cards are stacked and buttons move under their text.
pub const NARROW: f32 = 620.0;

// ----- look of the Settings window -----

/// Adds Windows' own font (Segoe UI) for the Settings window. Byte's speech bubble keeps its font.
pub fn add_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let fallback = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let dir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    for (family, file) in [("ui", "segoeui.ttf"), ("ui-bold", "seguisb.ttf")] {
        let mut list = fallback.clone();
        if let Ok(bytes) = std::fs::read(format!("{dir}\\Fonts\\{file}")) {
            fonts.font_data.insert(family.into(), std::sync::Arc::new(egui::FontData::from_owned(bytes)));
            list.insert(0, family.into());
        }
        fonts.families.insert(FontFamily::Name(family.into()), list);
    }
    ctx.set_fonts(fonts);
}

pub fn font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("ui".into()))
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("ui-bold".into()))
}

/// Colors and text sizes for everything inside the Settings window.
pub fn apply_look(ui: &mut Ui) {
    let style = ui.style_mut();
    for (kind, size) in [(egui::TextStyle::Body, 14.0), (egui::TextStyle::Button, 14.0), (egui::TextStyle::Small, 11.0), (egui::TextStyle::Heading, 20.0)] {
        style.text_styles.insert(kind, font(size));
    }
    let mut v = egui::Visuals::dark();
    v.panel_fill = WINDOW;
    v.window_fill = CARD;
    v.extreme_bg_color = Color32::from_rgb(24, 24, 24);
    v.hyperlink_color = LINK;
    v.selection.bg_fill = ACCENT;
    v.selection.stroke = Stroke::new(1.0, ON_ACCENT);
    v.widgets.noninteractive.fg_stroke.color = Color32::from_rgb(222, 222, 224);
    v.widgets.noninteractive.bg_stroke.color = LINE;
    for (w, fill) in [(&mut v.widgets.inactive, BUTTON), (&mut v.widgets.hovered, Color32::from_rgb(64, 64, 64)), (&mut v.widgets.active, SELECTED)] {
        w.bg_fill = fill;
        w.weak_bg_fill = fill;
        w.fg_stroke.color = TEXT;
        w.corner_radius = 4.into();
    }
    style.visuals = v;
}

pub fn window_frame() -> egui::Frame {
    egui::Frame::new().fill(WINDOW).inner_margin(egui::Margin::symmetric(14, 10))
}

/// One entry of the page list: the open page has a gray plate with a blue bar.
pub fn tab(ui: &mut Ui, text: &str, selected: bool) -> bool {
    let galley = ui.painter().layout_no_wrap(text.into(), font(14.0), TEXT);
    let (rect, resp) = ui.allocate_exact_size(galley.size() + vec2(22.0, 13.0), Sense::click());
    label_for(&resp, Role::Tab, text);
    let on = ui.ctx().animate_bool_with_time_and_easing(resp.id.with("on"), selected, HOVER_TIME, cubic_out);
    let hot = ui.ctx().animate_bool_with_time_and_easing(resp.id.with("hot"), resp.hovered(), 0.12, cubic_out);
    let p = ui.painter();
    p.rect_filled(rect, 4.0, SELECTED.gamma_multiply(on.max(hot * 0.6)));
    focus_ring(p, &resp, rect);
    let color = DIM.lerp_to_gamma(TEXT, on.max(hot));
    p.galley_with_override_text_color(rect.center() - galley.size() * 0.5, galley, color);
    if on > 0.01 {
        p.rect_filled(Rect::from_center_size(pos2(rect.center().x, rect.bottom() - 1.5), vec2(18.0 * on, 3.0)), 1.5, ACCENT);
    }
    resp.clicked()
}

/// A page that was just opened fades in and slides up into place.
pub fn page_enters(ui: &mut Ui, page: u8) {
    let id = egui::Id::unique("page-enters");
    let now = ui.input(|i| i.time);
    let since = match ui.data(|d| d.get_temp::<(u8, f64)>(id)) {
        Some((p, at)) if p == page => now - at,
        _ => {
            ui.data_mut(|d| d.insert_temp(id, (page, now)));
            0.0
        }
    };
    let k = cubic_out((since as f32 / 0.22).clamp(0.0, 1.0));
    if k < 1.0 {
        ui.set_opacity(0.35 + 0.65 * k); // never quite empty, even if a slow PC lingers on the first frame
        ui.add_space(14.0 * (1.0 - k));
        ui.ctx().request_repaint();
    }
}

/// Small text with a colored dot in front, for a layout that runs from right to left.
pub fn status(ui: &mut Ui, text: &str, fine: bool) {
    ui.label(egui::RichText::new(text).font(font(12.0)).color(DIM));
    let (dot, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
    ui.painter().circle_filled(dot.center(), 3.0, if fine { ACCENT } else { Color32::from_rgb(246, 199, 72) });
}

/// Tells screen readers what a hand-drawn control is.
fn label_for(resp: &Response, kind: Role, text: &str) {
    resp.widget_info(|| WidgetInfo::labeled(kind, true, text));
}

pub fn focus_ring(p: &egui::Painter, resp: &Response, rect: Rect) {
    if resp.gained_focus() {
        resp.scroll_to_me(None); // reached with the Tab key: bring it into view
    }
    if resp.has_focus() {
        p.rect_stroke(rect.expand(1.0), 5.0, Stroke::new(1.5, Color32::WHITE), StrokeKind::Outside);
    }
}

// ----- icons, drawn with lines on a 24 x 24 grid -----

#[derive(Clone, Copy)]
pub enum Icon {
    Issue,
    Merge,
    Tag,
    External,
    Person,
    Mail,
    Boxes,
    Page,
    Copy,
    Download,
    Refresh,
    Layers,
    Check,
    Plane,
    Briefcase,
    Camera,
    Resize,
    Eye,
    Drop,
    Smile,
    Sun,
    Moon,
    Bolt,
    Heart,
    Antenna,
    Fur,
    Wave,
    Walk,
    Jump,
    Clock,
    Chat,
    Letter,
    Bell,
    Disk,
    Chip,
    Memory,
    Cup,
    Monitor,
    Power,
    Folder,
    Trash,
}

pub fn icon(p: &egui::Painter, center: Pos2, size: f32, kind: Icon, color: Color32) {
    let k = size / 24.0;
    let at = |x: f32, y: f32| center + vec2(x - 12.0, y - 12.0) * k;
    let stroke = Stroke::new((1.9 * k).max(1.2), color);
    let line = |pts: &[(f32, f32)]| {
        p.add(Shape::line(pts.iter().map(|&(x, y)| at(x, y)).collect(), stroke));
    };
    let shape = |pts: &[(f32, f32)]| {
        p.add(Shape::closed_line(pts.iter().map(|&(x, y)| at(x, y)).collect(), stroke));
    };
    let ring = |x: f32, y: f32, r: f32| {
        p.circle_stroke(at(x, y), r * k, stroke);
    };
    let dot = |x: f32, y: f32, r: f32| {
        p.circle_filled(at(x, y), r * k, color);
    };
    let round = |x0: f32, y0: f32, x1: f32, y1: f32, r: f32| {
        p.rect_stroke(Rect::from_min_max(at(x0, y0), at(x1, y1)), r * k, stroke, StrokeKind::Middle);
    };
    let curve = |x: f32, y: f32, r: f32, from: f32, to: f32| {
        p.add(Shape::line(crate::arc(at(x, y), r * k, from.to_radians(), to.to_radians(), 20), stroke));
    };
    match kind {
        Icon::Issue => {
            ring(12.0, 12.0, 9.5);
            dot(12.0, 12.0, 2.0);
        }
        Icon::Merge => {
            ring(6.0, 5.5, 2.8);
            ring(6.0, 18.5, 2.8);
            ring(18.0, 18.5, 2.8);
            line(&[(6.0, 8.5), (6.0, 15.5)]);
            line(&[(18.0, 15.5), (18.0, 9.0), (16.5, 6.5), (14.0, 5.5), (11.5, 5.5)]);
        }
        Icon::Tag => {
            shape(&[(3.0, 4.5), (4.5, 3.0), (12.0, 3.0), (21.0, 12.0), (21.0, 13.5), (13.5, 21.0), (12.0, 21.0), (3.0, 12.0)]);
            dot(7.8, 7.8, 1.6);
        }
        Icon::External => {
            line(&[(12.0, 4.5), (5.0, 4.5), (4.0, 5.5), (4.0, 19.0), (5.0, 20.0), (18.5, 20.0), (19.5, 19.0), (19.5, 12.0)]);
            line(&[(15.0, 3.0), (21.0, 3.0), (21.0, 9.0)]);
            line(&[(21.0, 3.0), (11.0, 13.0)]);
        }
        Icon::Person => {
            ring(12.0, 7.5, 4.3);
            curve(12.0, 21.5, 8.0, 183.0, 357.0);
        }
        Icon::Mail => {
            round(2.5, 4.5, 21.5, 19.5, 2.5);
            line(&[(3.0, 7.0), (12.0, 13.5), (21.0, 7.0)]);
        }
        Icon::Boxes => {
            for (x, y) in [(3.0, 3.0), (14.0, 3.0), (3.0, 14.0), (14.0, 14.0)] {
                round(x, y, x + 7.0, y + 7.0, 1.5);
            }
        }
        Icon::Page => {
            shape(&[(14.0, 2.5), (6.0, 2.5), (4.5, 4.0), (4.5, 20.0), (6.0, 21.5), (18.0, 21.5), (19.5, 20.0), (19.5, 8.0)]);
            line(&[(14.0, 2.5), (14.0, 8.0), (19.5, 8.0)]);
            line(&[(8.5, 13.0), (15.5, 13.0)]);
            line(&[(8.5, 17.0), (15.5, 17.0)]);
        }
        Icon::Copy => {
            round(8.5, 8.5, 21.0, 21.0, 2.0);
            line(&[(5.0, 15.5), (3.5, 15.5), (3.0, 14.5), (3.0, 4.0), (4.0, 3.0), (14.5, 3.0), (15.5, 3.5), (15.5, 5.0)]);
        }
        Icon::Download => {
            line(&[(12.0, 3.0), (12.0, 15.0)]);
            line(&[(7.0, 10.0), (12.0, 15.0), (17.0, 10.0)]);
            line(&[(3.0, 15.5), (3.0, 20.0), (4.0, 21.0), (20.0, 21.0), (21.0, 20.0), (21.0, 15.5)]);
        }
        Icon::Refresh => {
            curve(12.0, 12.0, 8.5, -30.0, -330.0);
            line(&[(20.5, 3.0), (20.0, 8.5), (14.5, 8.0)]);
        }
        Icon::Layers => {
            shape(&[(12.0, 2.5), (21.5, 7.5), (12.0, 12.5), (2.5, 7.5)]);
            line(&[(2.5, 12.0), (12.0, 17.0), (21.5, 12.0)]);
            line(&[(2.5, 16.5), (12.0, 21.5), (21.5, 16.5)]);
        }
        Icon::Check => line(&[(4.0, 12.5), (9.5, 18.0), (20.0, 6.5)]),
        Icon::Plane => {
            shape(&[(21.5, 2.5), (14.5, 21.5), (10.5, 13.5), (2.5, 9.5)]);
            line(&[(21.5, 2.5), (10.5, 13.5)]);
        }
        Icon::Briefcase => {
            round(2.5, 7.0, 21.5, 20.5, 2.0);
            line(&[(8.0, 7.0), (8.0, 4.5), (9.0, 3.5), (15.0, 3.5), (16.0, 4.5), (16.0, 7.0)]);
            line(&[(2.5, 13.0), (21.5, 13.0)]);
        }
        Icon::Camera => {
            round(3.0, 3.0, 21.0, 21.0, 5.0);
            ring(12.0, 12.0, 4.3);
            dot(17.2, 6.8, 1.4);
        }
        Icon::Resize => {
            line(&[(14.0, 3.5), (20.5, 3.5), (20.5, 10.0)]);
            line(&[(10.0, 20.5), (3.5, 20.5), (3.5, 14.0)]);
            line(&[(20.5, 3.5), (13.8, 10.2)]);
            line(&[(3.5, 20.5), (10.2, 13.8)]);
        }
        Icon::Eye => {
            let lid = |dir: f32| [(2.0, 0.0), (5.0, 3.9), (8.5, 6.2), (12.0, 6.9), (15.5, 6.2), (19.0, 3.9), (22.0, 0.0)].map(|(x, y)| (x, 12.0 + y * dir));
            line(&lid(-1.0));
            line(&lid(1.0));
            ring(12.0, 12.0, 3.0);
        }
        Icon::Drop => shape(&[(12.0, 2.5), (17.0, 9.2), (18.6, 13.4), (17.7, 17.3), (15.0, 20.2), (12.0, 21.2), (9.0, 20.2), (6.3, 17.3), (5.4, 13.4), (7.0, 9.2)]),
        Icon::Smile => {
            ring(12.0, 12.0, 9.5);
            dot(8.7, 9.6, 1.4);
            dot(15.3, 9.6, 1.4);
            curve(12.0, 12.4, 4.9, 25.0, 155.0);
        }
        Icon::Sun => {
            ring(12.0, 12.0, 4.0);
            for i in 0..8 {
                let (y, x) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                line(&[(12.0 + 7.2 * x, 12.0 + 7.2 * y), (12.0 + 10.0 * x, 12.0 + 10.0 * y)]);
            }
        }
        Icon::Moon => {
            curve(12.0, 12.0, 9.0, 7.6, 262.4);
            curve(16.5, 7.5, 7.2, 52.1, 217.9);
        }
        Icon::Bolt => shape(&[(13.5, 2.5), (5.0, 13.5), (11.3, 13.5), (10.5, 21.5), (19.0, 10.2), (12.7, 10.2)]),
        Icon::Heart => shape(&[(12.0, 20.5), (4.2, 12.7), (2.7, 9.0), (3.9, 5.7), (7.2, 4.2), (10.2, 5.1), (12.0, 7.4), (13.8, 5.1), (16.8, 4.2), (20.1, 5.7), (21.3, 9.0), (19.8, 12.7)]),
        Icon::Antenna => {
            ring(12.0, 6.3, 3.6);
            line(&[(12.0, 9.9), (12.0, 20.5)]);
            line(&[(6.0, 20.5), (18.0, 20.5)]);
        }
        Icon::Fur => {
            line(&[(3.0, 20.0), (21.0, 20.0)]);
            for (from, to, top) in [(6.0, 3.8, 9.0), (10.0, 9.0, 4.5), (14.0, 15.0, 4.5), (18.0, 20.2, 9.0)] {
                line(&[(from, 20.0), (to, top)]);
            }
        }
        Icon::Wave => {
            for y in [7.0, 12.0, 17.0] {
                let pts: Vec<_> = (0..=18).map(|i| (3.0 + i as f32, y + 1.9 * (i as f32 * 0.7).sin())).collect();
                line(&pts);
            }
        }
        Icon::Walk => {
            line(&[(2.5, 12.0), (21.5, 12.0)]);
            line(&[(7.0, 7.5), (2.5, 12.0), (7.0, 16.5)]);
            line(&[(17.0, 7.5), (21.5, 12.0), (17.0, 16.5)]);
        }
        Icon::Jump => {
            line(&[(12.0, 16.5), (12.0, 3.0)]);
            line(&[(6.5, 8.5), (12.0, 3.0), (17.5, 8.5)]);
            line(&[(4.0, 21.0), (20.0, 21.0)]);
        }
        Icon::Clock => {
            ring(12.0, 12.0, 9.5);
            line(&[(12.0, 6.5), (12.0, 12.0), (15.8, 14.2)]);
        }
        Icon::Chat => shape(&[(4.0, 3.5), (20.0, 3.5), (21.5, 5.0), (21.5, 15.5), (20.0, 17.0), (11.5, 17.0), (7.0, 21.0), (7.0, 17.0), (4.0, 17.0), (2.5, 15.5), (2.5, 5.0)]),
        Icon::Letter => {
            line(&[(4.0, 20.0), (12.0, 4.0), (20.0, 20.0)]);
            line(&[(7.0, 14.5), (17.0, 14.5)]);
        }
        Icon::Bell => {
            shape(&[(3.8, 17.5), (6.0, 14.5), (6.0, 9.8), (7.8, 5.8), (12.0, 3.8), (16.2, 5.8), (18.0, 9.8), (18.0, 14.5), (20.2, 17.5)]);
            curve(12.0, 18.7, 2.7, 10.0, 170.0);
        }
        Icon::Disk => {
            round(2.5, 6.0, 21.5, 18.0, 2.5);
            line(&[(6.0, 12.0), (12.5, 12.0)]);
            dot(17.4, 12.0, 1.5);
        }
        Icon::Chip => {
            round(5.8, 5.8, 18.2, 18.2, 2.0);
            round(9.8, 9.8, 14.2, 14.2, 0.8);
            for a in [9.0, 15.0] {
                for (from, to) in [(2.3, 5.8), (18.2, 21.7)] {
                    line(&[(a, from), (a, to)]);
                    line(&[(from, a), (to, a)]);
                }
            }
        }
        Icon::Memory => {
            round(2.5, 6.5, 21.5, 16.0, 1.5);
            for x in [7.0, 12.0, 17.0] {
                line(&[(x, 9.5), (x, 13.0)]);
                line(&[(x, 16.0), (x, 19.0)]);
            }
        }
        Icon::Cup => {
            line(&[(4.0, 8.5), (17.0, 8.5), (17.0, 15.5), (14.0, 20.0), (7.0, 20.0), (4.0, 15.5), (4.0, 8.5)]);
            curve(17.0, 12.3, 3.6, -80.0, 80.0);
            line(&[(8.0, 5.5), (8.0, 3.0)]);
            line(&[(13.0, 5.5), (13.0, 3.0)]);
        }
        Icon::Monitor => {
            round(2.5, 4.0, 21.5, 16.5, 2.0);
            line(&[(12.0, 16.5), (12.0, 20.5)]);
            line(&[(7.5, 20.5), (16.5, 20.5)]);
        }
        Icon::Power => {
            curve(12.0, 13.0, 8.5, -55.0, 235.0);
            line(&[(12.0, 2.5), (12.0, 11.5)]);
        }
        Icon::Folder => shape(&[(3.0, 5.0), (9.5, 5.0), (11.5, 7.5), (21.0, 7.5), (21.0, 19.5), (3.0, 19.5)]),
        Icon::Trash => {
            line(&[(3.5, 6.0), (20.5, 6.0)]);
            line(&[(8.5, 6.0), (9.5, 3.0), (14.5, 3.0), (15.5, 6.0)]);
            line(&[(5.5, 6.0), (6.7, 21.0), (17.3, 21.0), (18.5, 6.0)]);
        }
    }
}

// ----- building blocks -----

/// 0 to 1 while the mouse is on something. (Testing builds can force it, for pictures.)
pub fn hover_amount(ui: &Ui, id: egui::Id, hovered: bool, name: &str) -> f32 {
    #[cfg(feature = "dev")]
    let hovered = hovered || std::env::var("BYTE_HOVER").is_ok_and(|h| h == name);
    let _ = name;
    ui.ctx().animate_bool_with_time_and_easing(id.with("hover"), hovered, HOVER_TIME, cubic_out)
}

pub fn button_width(ui: &Ui, text: &str, with_icon: bool) -> f32 {
    ui.painter().layout_no_wrap(text.into(), font(14.0), TEXT).size().x + if with_icon { 50.0 } else { 26.0 }
}

pub fn button(ui: &Ui, rect: Rect, id: impl std::hash::Hash + std::fmt::Debug, text: &str, sign: Option<Icon>, blue: bool) -> bool {
    button_in(ui, rect, id, text, sign, if blue { BLUE } else { GRAY })
}

/// Colors of a button: at rest, under the mouse, and its text.
#[derive(Clone, Copy)]
pub struct ButtonLook {
    pub base: Color32,
    pub over: Color32,
    pub ink: Color32,
}
pub const GRAY: ButtonLook = ButtonLook { base: BUTTON, over: Color32::from_rgb(68, 68, 68), ink: TEXT };
pub const BLUE: ButtonLook = ButtonLook { base: ACCENT, over: Color32::from_rgb(112, 208, 255), ink: ON_ACCENT };
pub const RED: ButtonLook = ButtonLook { base: Color32::from_rgb(74, 42, 42), over: Color32::from_rgb(150, 48, 46), ink: Color32::from_rgb(255, 196, 190) };

pub fn button_in(ui: &Ui, rect: Rect, id: impl std::hash::Hash + std::fmt::Debug, text: &str, sign: Option<Icon>, look: ButtonLook) -> bool {
    let resp = ui.interact(rect, ui.scope_id().with(id), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    label_for(&resp, Role::Button, text);
    let hot = hover_amount(ui, resp.id, resp.hovered(), text);
    let ButtonLook { base, over, ink } = look;
    let mut fill = base.lerp_to_gamma(over, hot);
    if resp.is_pointer_button_down_on() {
        fill = crate::darken(fill, 0.85);
    }
    let p = ui.painter();
    p.rect(rect, 4.0, fill, Stroke::new(1.0, crate::lighten(fill, 0.06)), StrokeKind::Inside);
    focus_ring(p, &resp, rect);
    let galley = p.layout_no_wrap(text.into(), font(14.0), ink);
    let shift = if sign.is_some() { 12.0 } else { 0.0 };
    let left = rect.center().x - galley.size().x * 0.5 + shift;
    if let Some(sign) = sign {
        icon(p, pos2(left - 15.0, rect.center().y), 15.0, sign, ink);
    }
    p.galley(pos2(left, rect.center().y - galley.size().y * 0.5), galley, ink);
    resp.clicked()
}

/// A button that copies `value` and says so for a moment.
fn copy_button(ui: &Ui, rect: Rect, id: &str, text: &str, sign: Option<Icon>, value: impl FnOnce() -> String) {
    let key = ui.scope_id().with(id).with("copied-at");
    let now = ui.input(|i| i.time);
    let copied = ui.data(|d| d.get_temp::<f64>(key)).is_some_and(|t| now - t < 1.6);
    let (text, sign) = if copied { ("Copied", Some(Icon::Check)) } else { (text, sign) };
    if button(ui, rect, id, text, sign, false) {
        ui.ctx().copy_text(value());
        ui.data_mut(|d| d.insert_temp(key, now));
    }
}

pub fn card(ui: &Ui, rect: Rect) {
    ui.painter().rect(rect, 6.0, CARD, Stroke::new(1.0, CARD_EDGE), StrokeKind::Inside);
}

pub fn full_row(ui: &mut Ui, height: f32) -> Rect {
    let width = ui.available_width();
    ui.allocate_exact_size(vec2(width, height), Sense::hover()).0
}

/// Text in one line, shortened with "…" when there isn't enough room. Vertically centered on `at`.
pub fn one_line(p: &egui::Painter, at: Pos2, text: &str, font: FontId, color: Color32, width: f32) -> f32 {
    let mut job = egui::text::LayoutJob::simple_singleline(text.into(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(0.0));
    let galley = p.layout_job(job);
    let size = galley.size();
    p.galley(pos2(at.x, at.y - size.y * 0.5), galley, color);
    size.x
}

/// An icon, a title, some explanation and one button.
fn info_row(ui: &mut Ui, sign: Icon, title: &str, text: &str, button_text: &str, button_icon: Option<Icon>, blue: bool, copy: Option<&dyn Fn() -> String>) -> bool {
    let narrow = ui.available_width() < NARROW;
    let bw = button_width(ui, button_text, button_icon.is_some());
    let text_w = ui.available_width() - 53.0 - 17.0 - if narrow { 0.0 } else { bw + 24.0 };
    let body = ui.painter().layout(text.into(), font(13.0), DIM, text_w);
    let text_h = 20.0 + if text.is_empty() { 0.0 } else { body.size().y + 2.0 };
    let rect = full_row(ui, text_h + 30.0 + if narrow { 42.0 } else { 0.0 });
    card(ui, rect);
    let top = rect.top() + 15.0;
    let p = ui.painter();
    icon(p, pos2(rect.left() + 26.0, top + text_h * 0.5), 19.0, sign, TEXT);
    one_line(p, pos2(rect.left() + 53.0, top + 9.0), title, font(14.0), TEXT, text_w);
    p.galley(pos2(rect.left() + 53.0, top + 22.0), body, DIM);
    let b = if narrow {
        Rect::from_min_size(pos2(rect.left() + 53.0, top + text_h + 9.0), vec2(bw, 32.0))
    } else {
        Rect::from_min_size(pos2(rect.right() - 17.0 - bw, rect.center().y - 16.0), vec2(bw, 32.0))
    };
    match copy {
        Some(value) => {
            copy_button(ui, b, title, button_text, button_icon, value);
            false
        }
        None => button(ui, b, title, button_text, button_icon, blue),
    }
}

struct LinkRow {
    sign: Icon,
    title: &'static str,
    value: String,
    copy: &'static str,
    /// Copied to the clipboard.
    copied: String,
    open: String,
    url: String,
}

/// Several rows in one card, each with a "copy" and a blue "open" button.
fn link_rows(ui: &mut Ui, rows: &[LinkRow]) {
    let narrow = ui.available_width() < NARROW;
    let row_h = if narrow { 84.0 } else { 49.0 };
    let rect = full_row(ui, rows.len() as f32 * row_h);
    card(ui, rect);
    let copy_w = rows.iter().map(|r| button_width(ui, r.copy, false)).fold(0.0, f32::max).max(112.0);
    let open_w = rows.iter().map(|r| button_width(ui, &r.open, false)).fold(0.0, f32::max).max(111.0);
    for (i, r) in rows.iter().enumerate() {
        let row = Rect::from_min_size(rect.min + vec2(0.0, i as f32 * row_h), vec2(rect.width(), row_h));
        let p = ui.painter();
        if i > 0 {
            p.hline(row.left() + 17.0..=row.right() - 17.0, row.top(), Stroke::new(1.0, LINE));
        }
        let y = if narrow { row.top() + 21.0 } else { row.center().y };
        icon(p, pos2(row.left() + 26.0, y), 19.0, r.sign, TEXT);
        one_line(p, pos2(row.left() + 53.0, y), r.title, font(14.0), TEXT, 130.0);
        let value_x = row.left() + 190.0;
        let (copy, open) = if narrow {
            let left = pos2(row.left() + 53.0, row.top() + 41.0);
            (Rect::from_min_size(left, vec2(copy_w, 32.0)), Rect::from_min_size(left + vec2(copy_w + 8.0, 0.0), vec2(open_w, 32.0)))
        } else {
            let right = pos2(row.right() - 17.0, y - 16.0);
            (
                Rect::from_min_size(right - vec2(open_w + 8.0 + copy_w, 0.0), vec2(copy_w, 32.0)),
                Rect::from_min_size(right - vec2(open_w, 0.0), vec2(open_w, 32.0)),
            )
        };
        let value_end = if narrow { row.right() - 17.0 } else { copy.left() - 10.0 };
        one_line(p, pos2(value_x, y), &r.value, font(13.0), DIM, value_end - value_x);
        copy_button(ui, copy, r.title, r.copy, None, || r.copied.clone());
        if button(ui, open, (r.title, "open"), &r.open, None, true) {
            win::open_url(&r.url);
        }
    }
}

/// The colors of one of the two big cards, at rest and under the mouse.
struct CardLook {
    fill: [Color32; 2],
    edge: [Color32; 2],
    bar: Color32,
}

const BLUE_CARD: CardLook = CardLook {
    fill: [Color32::from_rgb(41, 47, 51), Color32::from_rgb(52, 71, 83)],
    edge: [Color32::from_rgb(63, 86, 99), Color32::from_rgb(92, 152, 184)],
    bar: ACCENT,
};
const GRAY_CARD: CardLook = CardLook {
    fill: [Color32::from_rgb(52, 52, 52), Color32::from_rgb(81, 81, 81)],
    edge: [Color32::from_rgb(98, 98, 98), Color32::from_rgb(190, 190, 190)],
    bar: Color32::from_rgb(241, 241, 241),
};

/// A card that lifts and lights up under the mouse. `head` draws the upper part and gets the
/// card's position. The links sit along the bottom. Clicking elsewhere on the card opens `url`.
fn big_card(ui: &Ui, rect: Rect, name: &str, look: &CardLook, url: &str, links: &[(Icon, &str, &str)], head: impl FnOnce(&egui::Painter, Rect, f32)) {
    let resp = ui.interact(rect, ui.scope_id().with(name), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    label_for(&resp, Role::Link, name);
    // Being on one of the links counts as being on the card.
    let hot = hover_amount(ui, resp.id, resp.contains_pointer(), name);
    let mix = |c: [Color32; 2]| c[0].lerp_to_gamma(c[1], hot);
    let r = rect.translate(vec2(0.0, -2.4 * hot));
    let p = ui.painter();
    if hot > 0.01 {
        p.add(egui::Shadow { offset: [0, 4], blur: 12, spread: 0, color: Color32::from_black_alpha((90.0 * hot) as u8) }.as_shape(r, 7.0));
    }
    p.rect(r, 7.0, mix(look.fill), Stroke::new(1.0, mix(look.edge)), StrokeKind::Inside);
    focus_ring(p, &resp, r);
    p.rect_filled(Rect::from_min_size(r.min + vec2(17.0, 0.0), vec2(32.0 + 64.0 * hot, 2.4)), 1.2, look.bar);
    let split = r.top() + 66.0;
    p.hline(r.left() + 1.0..=r.right() - 1.0, split, Stroke::new(1.0, mix(look.edge).gamma_multiply(0.7)));
    let arrow = pos2(r.right() - 23.0 + 1.5 * hot, r.top() + 34.0 - 1.5 * hot);
    icon(p, arrow, 14.0, Icon::External, DIM.lerp_to_gamma(look.bar, hot));
    head(p, r, hot);

    let mut x = r.left() + 9.0;
    for (sign, text, link) in links {
        let galley = ui.painter().layout_no_wrap((*text).into(), font(14.0), TEXT);
        let area = Rect::from_min_size(pos2(x, split + 4.0), vec2(galley.size().x + 38.0, 29.0));
        let resp = ui.interact(area, ui.scope_id().with((name, *text)), Sense::click()).on_hover_text(*link).on_hover_cursor(egui::CursorIcon::PointingHand);
        label_for(&resp, Role::Link, text);
        let on = hover_amount(ui, resp.id, resp.hovered(), text);
        let p = ui.painter();
        p.rect_filled(area, 4.0, Color32::from_black_alpha((60.0 * on) as u8));
        focus_ring(p, &resp, area);
        icon(p, pos2(area.left() + 15.0, area.center().y), 14.5, *sign, TEXT);
        p.galley(pos2(area.left() + 29.0, area.center().y - galley.size().y * 0.5), galley, TEXT);
        if resp.clicked() {
            win::open_url(link);
        }
        x = area.right() + 3.0;
    }
    if resp.clicked() {
        win::open_url(url);
    }
}

/// The flag as cloth: narrow strips that ride on a wave which grows away from the pole side.
fn waving_flag(p: &egui::Painter, rect: Rect, tex: egui::TextureId, t: f32, hot: f32) {
    const STRIPS: usize = 32;
    let mut mesh = egui::Mesh::with_texture(tex);
    let amp = rect.height() * (0.045 + 0.03 * hot);
    for i in 0..=STRIPS {
        let u = i as f32 / STRIPS as f32;
        let phase = u * 7.5 - t * 3.2;
        let y = phase.sin() * amp * (0.25 + u);
        // Light falls on the slopes facing left, so the folds stay visible.
        let light = 0.92 + 0.08 * phase.cos() * (0.3 + 0.7 * u);
        let color = Color32::from_gray((255.0 * light) as u8);
        for v in [0.0, 1.0] {
            let pos = pos2(rect.left() + rect.width() * u, rect.top() + rect.height() * v + y);
            mesh.vertices.push(Vertex { pos, uv: pos2(u, v), color });
        }
        if i > 0 {
            let n = i as u32 * 2;
            mesh.add_triangle(n - 2, n - 1, n);
            mesh.add_triangle(n - 1, n, n + 1);
        }
    }
    p.add(mesh);
}

/// Two quick beats and a pause, like a real heart.
fn heartbeat(t: f32) -> f32 {
    let s = t.rem_euclid(1.3);
    let beat = |at: f32| (1.0 - ((s - at) / 0.13).abs()).max(0.0);
    1.0 + 0.24 * beat(0.13) + 0.16 * beat(0.42)
}

// ----- the page -----

impl Pet {
    pub fn page_about(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        ui.add_space(4.0);
        ui.label(egui::RichText::new("About").font(bold(20.0)).color(TEXT));
        ui.add_space(12.0);
        self.about_top(ui);
        ui.add_space(12.0);
        self.about_cards(ui);

        ui.add_space(24.0);
        ui.label(egui::RichText::new("Contact and support").font(bold(15.0)).color(TEXT));
        ui.add_space(9.0);

        let repo = format!("https://github.com/{}", update::REPO);
        let short = |url: &str| url.trim_start_matches("https://").trim_start_matches("www.").trim_end_matches('/').to_string();
        let page = |sign, title, url: String, open: &str| LinkRow { sign, title, value: short(&url), copy: "Copy link", copied: url.clone(), open: open.into(), url };
        let mut rows = vec![LinkRow {
            sign: Icon::Mail,
            title: "Email",
            value: AUTHOR_EMAIL.into(),
            copy: "Copy address",
            copied: AUTHOR_EMAIL.into(),
            open: "Send email".into(),
            url: format!("mailto:{AUTHOR_EMAIL}"),
        }];
        for (name, sign, url) in SOCIALS {
            if !url.is_empty() {
                rows.push(page(sign, name, url.into(), &format!("Open {name}")));
            }
        }
        rows.push(LinkRow { value: "Download page on GitHub".into(), ..page(Icon::Download, "Share Byte", format!("{repo}/releases/latest"), "Open page") });
        link_rows(ui, &rows);

        ui.add_space(4.0);
        self.about_update(ui);
        ui.add_space(4.0);
        let details = || self.diagnostics();
        info_row(
            ui,
            Icon::Page,
            "Details for a bug report",
            "Copy Byte's version, mood, hardware and display details to paste into a report. Your name and files are not included.",
            "Copy details",
            Some(Icon::Copy),
            false,
            Some(&details),
        );
        ui.add_space(4.0);
        let license = "Byte is free software under the MIT License. You can use, change and share it as long as the copyright notice stays with it. It comes with no warranty.";
        if info_row(ui, Icon::Page, "License", license, "View license", None, false, None) {
            win::open_url(&format!("{repo}/blob/main/LICENSE"));
        }
        ui.add_space(4.0);
        if info_row(ui, Icon::Layers, "Built with", "Rust, egui, sysinfo and Sculta.", "View projects", None, false, None) {
            win::open_url(&format!("{repo}#-thanks"));
        }
    }

    /// Byte itself, its name and version.
    fn about_top(&mut self, ui: &mut Ui) {
        let narrow = ui.available_width() < NARROW;
        let rect = full_row(ui, if narrow { 168.0 } else { 126.0 });
        card(ui, rect);
        self.about_pet(ui, rect.min + vec2(58.0, 116.0));
        let p = ui.painter();
        let x = rect.left() + 113.0;
        let width = rect.right() - x - 17.0 - if narrow { 0.0 } else { 210.0 };
        let name = p.text(pos2(x, rect.top() + 34.0), Align2::LEFT_CENTER, "Byte", bold(27.0), TEXT);
        p.text(pos2(name.right() + 11.0, rect.top() + 38.0), Align2::LEFT_CENTER, format!("{} · Stable", install::VERSION), font(13.0), DIM);
        one_line(p, pos2(x, rect.top() + 63.0), "A furry pet that shows how your PC feels.", font(14.0), TEXT, width);
        one_line(p, pos2(x, rect.top() + 83.0), &format!("Byte is {} right now.", self.mood.name()), font(13.0), DIM, width);
        one_line(p, pos2(x, rect.top() + 101.0), &format!("© 2026 {AUTHOR_NAME}"), font(13.0), DIM, width);

        let (new_w, quit_w) = (button_width(ui, "What's new", false), button_width(ui, "Quit Byte", false));
        let left = if narrow { pos2(x, rect.top() + 120.0) } else { pos2(rect.right() - 21.0 - quit_w - 8.0 - new_w, rect.center().y - 16.0) };
        if button(ui, Rect::from_min_size(left, vec2(new_w, 32.0)), "new", "What's new", None, false) {
            win::open_url(&format!("https://github.com/{}/releases", update::REPO));
        }
        if button(ui, Rect::from_min_size(left + vec2(new_w + 8.0, 0.0), vec2(quit_w, 32.0)), "quit", "Quit Byte", None, false) {
            ui.ctx().send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Close);
        }
    }

    /// The same Byte as on the desktop, standing at `feet`: same mood, moves and fur. Click to poke it.
    pub fn about_pet(&mut self, ui: &mut Ui, feet: Pos2) {
        const SCALE: f32 = 0.78;
        let area = Rect::from_min_max(feet - vec2(46.0, 98.0), feet + vec2(46.0, 0.0));
        let resp = ui.interact(area, ui.scope_id().with("pet"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        label_for(&resp, Role::Button, "Poke Byte");
        if resp.clicked() {
            self.poke();
        }
        // Byte is drawn at its normal size around (0, 0) and then shrunk into place.
        let to_page = TSTransform::new(feet.to_vec2(), SCALE);
        let mouse = win::cursor_pos().zip(ui.input(|i| i.viewport().inner_rect));
        let look_at = mouse.map(|((x, y), window)| to_page.inverse() * (pos2(x / self.ppp, y / self.ppp) - window.min.to_vec2()));
        let bubble = self.bubble.take(); // it only talks on the desktop
        let p = ui.painter().with_clip_rect(ui.clip_rect());
        let first = p.add(Shape::Noop);
        let mut unscaled = p.clone();
        unscaled.set_clip_rect(to_page.inverse() * ui.clip_rect());
        let space = Rect::from_min_max(pos2(-crate::WIN_W * 0.5, -crate::WIN_H), pos2(crate::WIN_W * 0.5, 0.0));
        self.draw(&unscaled, space, look_at, resp.hovered());
        let last = p.add(Shape::Noop);
        ui.ctx().graphics_mut(|g| g.entry(p.layer_id()).transform_range(first, last, to_page));
        self.bubble = bubble;
        focus_ring(&p, &resp, area);
    }

    /// The maker's card with the flag, and the GitHub card.
    fn about_cards(&mut self, ui: &mut Ui) {
        const H: f32 = 103.0;
        let narrow = ui.available_width() < NARROW;
        let rect = full_row(ui, if narrow { H * 2.0 + 8.0 } else { H });
        let w = if narrow { rect.width() } else { (rect.width() - 8.0) * 0.5 };
        let one = Rect::from_min_size(rect.min, vec2(w, H));
        let two = if narrow { one.translate(vec2(0.0, H + 8.0)) } else { one.translate(vec2(w + 8.0, 0.0)) };
        let me = format!("https://github.com/{AUTHOR_GITHUB}");
        let repo = format!("https://github.com/{}", update::REPO);
        let (t, flag, mark) = (self.t, self.flag_tex.id(), self.github_tex.id());

        let links = [
            (Icon::Person, "Profile", me.as_str()),
            (Icon::Boxes, "All projects", &format!("{me}?tab=repositories")),
            (Icon::Mail, "Email", &format!("mailto:{AUTHOR_EMAIL}")),
        ];
        big_card(ui, one, AUTHOR_NAME, &BLUE_CARD, &me, &links, |p, r, hot| {
            waving_flag(p, Rect::from_min_size(r.min + vec2(15.0, 23.0), vec2(46.0, 23.7)), flag, t, hot);
            let x = r.left() + 74.0;
            one_line(p, pos2(x, r.top() + 25.0), AUTHOR_NAME, bold(15.0), TEXT, r.right() - x - 40.0);
            let y = r.top() + 45.0;
            let before = p.text(pos2(x, y), Align2::LEFT_CENTER, "Made with", font(13.0), LINK);
            heart(p, pos2(before.right() + 11.5, y - 0.8), 4.6 * heartbeat(t), LOVE);
            p.text(pos2(before.right() + 23.0, y), Align2::LEFT_CENTER, "in Sri Lanka", font(13.0), LINK);
        });

        let links = [
            (Icon::Issue, "Issues", &*format!("{repo}/issues")),
            (Icon::Merge, "Pull requests", &format!("{repo}/pulls")),
            (Icon::Tag, "Releases", &format!("{repo}/releases")),
        ];
        big_card(ui, two, "GitHub repository", &GRAY_CARD, &repo, &links, |p, r, _| {
            let tile = Rect::from_min_size(r.min + vec2(17.0, 14.0), vec2(40.0, 40.0));
            p.rect_filled(tile, 8.0, Color32::from_rgb(242, 241, 246));
            p.image(mark, tile.shrink(8.0), crate::UV_FULL, Color32::from_rgb(30, 31, 34));
            let x = r.left() + 69.0;
            one_line(p, pos2(x, r.top() + 25.0), "GitHub repository", bold(15.0), TEXT, r.right() - x - 40.0);
            one_line(p, pos2(x, r.top() + 45.0), update::REPO, font(13.0), DIM, r.right() - x - 40.0);
        });
    }

    /// What to say about updates, the text of the button and whether it is a blue one.
    pub fn update_status(&self) -> (String, &'static str, bool) {
        use update::State;
        match self.updater.state() {
            State::Available(r) => (format!("Byte {} is ready to install.", r.version), "Update now", true),
            State::Downloading(r, f) => (format!("Downloading Byte {}: {:.0}%", r.version, f * 100.0), "Please wait", false),
            State::Installing(r) => (format!("Installing Byte {}...", r.version), "Please wait", false),
            State::Checking => ("Checking...".into(), "Please wait", false),
            State::UpToDate => ("You have the latest version.".into(), "Check now", false),
            State::Failed(why) => (why.clone(), "Check now", false),
            State::Idle => ("See if a newer Byte is out.".into(), "Check now", false),
        }
    }

    /// Shown over the Settings window while a new version is waiting.
    pub fn update_popup(&mut self, ui: &mut Ui) {
        let Some(new) = self.updater.available().filter(|_| !self.update_later) else { return };
        let width = (ui.ctx().content_rect().width() - 80.0).min(400.0);
        let frame = egui::Frame::new().fill(CARD).stroke(Stroke::new(1.0, Color32::from_rgb(70, 70, 72))).corner_radius(10.0).inner_margin(20.0);
        let popup = egui::Modal::new(egui::Id::unique("update-popup")).backdrop_color(Color32::from_black_alpha(150)).frame(frame).show(ui.ctx(), |ui| {
            apply_look(ui);
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            ui.set_width(width);
            let rect = full_row(ui, 112.0);
            self.about_pet(ui, rect.min + vec2(46.0, 106.0));
            let x = rect.left() + 106.0;
            let p = ui.painter();
            one_line(p, pos2(x, rect.top() + 21.0), "New update available!", bold(20.0), TEXT, rect.right() - x);
            one_line(p, pos2(x, rect.top() + 49.0), &format!("Byte {} is out. You have {}.", new.version, install::VERSION), font(14.0), TEXT, rect.right() - x);
            let more = p.layout("Byte closes for a moment and comes back updated. Your settings stay.".into(), font(13.0), DIM, rect.right() - x);
            p.galley(pos2(x, rect.top() + 64.0), more, DIM);
            ui.add_space(16.0);
            let row = full_row(ui, 34.0);
            let mut pressed = "";
            let mut right = row.right();
            for (text, blue) in [("Update now", true), ("Later", false), ("What's new", false)] {
                let w = button_width(ui, text, false);
                let at = if text == "What's new" { row.left() } else { right - w };
                if button(ui, Rect::from_min_size(pos2(at, row.top()), vec2(w, 34.0)), text, text, None, blue) {
                    pressed = text;
                }
                right -= w + 8.0;
            }
            pressed
        });
        match popup.inner {
            "Update now" => {
                self.tab = crate::Tab::App; // shows how far the download is
                self.start_update();
            }
            "What's new" => win::open_url(&new.page),
            "Later" => self.update_later = true,
            _ if popup.should_close() => self.update_later = true,
            _ => {}
        }
    }

    pub fn press_update(&mut self, action: &str) {
        match action {
            "Update now" => self.start_update(),
            "Check now" => self.updater.check(),
            _ => {}
        }
    }

    fn about_update(&mut self, ui: &mut Ui) {
        let (text, action, blue) = self.update_status();
        if info_row(ui, Icon::Refresh, "Updates", &text, action, None, blue, None) {
            self.press_update(action);
        }
    }

    /// The status line at the bottom of the About page.
    pub fn about_footer(&self, ui: &mut Ui) {
        let p = ui.painter();
        let area = ui.available_rect_before_wrap();
        let y = area.top() + 11.0;
        let pill = p.layout_no_wrap(format!("v{}", install::VERSION), font(12.0), TEXT);
        let rect = Rect::from_min_size(pos2(area.left() + 1.0, area.top()), vec2(pill.size().x + 18.0, 22.0));
        p.rect_stroke(rect, 11.0, Stroke::new(1.0, LINE), StrokeKind::Inside);
        p.galley(rect.center() - pill.size() * 0.5, pill, TEXT);
        let mut x = rect.right() + 16.0;
        for (name, value) in [("CPU", format!("{:.0}%", self.stats.cpu)), ("Memory", format!("{:.0}%", self.stats.mem)), ("Awake", fmt_duration(self.started.elapsed().as_secs()))] {
            let n = p.text(pos2(x, y), Align2::LEFT_CENTER, name, font(12.0), DIM);
            let v = p.text(pos2(n.right() + 5.0, y), Align2::LEFT_CENTER, value, font(12.0), TEXT);
            x = v.right() + 18.0;
        }
        let note = p.layout_no_wrap("Updates every 1 s".into(), font(12.0), TEXT);
        let nx = area.right() - note.size().x - 2.0;
        if nx > x + 14.0 {
            p.circle_filled(pos2(nx - 9.0, y), 3.0, ACCENT);
            p.galley(pos2(nx, y - note.size().y * 0.5), note, TEXT);
        }
        ui.allocate_space(vec2(area.width(), 22.0));
    }

    /// Facts that help with a bug report. Leaves out the computer's and the user's name.
    fn diagnostics(&self) -> String {
        let s = &self.settings;
        format!(
            "Byte {}\nMood: {}\nWindows: {}\nProcessor: {} cores, {:.0}% in use\nMemory: {} of {}\nDisplay scale: {:.0}%\nByte size: {:.0}%\nRunning for: {}",
            install::VERSION,
            self.mood.name(),
            System::long_os_version().unwrap_or_default(),
            self.stats.cores,
            self.stats.cpu,
            fmt_bytes(self.stats.mem_used),
            fmt_bytes(self.stats.mem_total),
            self.ppp * 100.0,
            s.size * 100.0,
            fmt_duration(self.started.elapsed().as_secs()),
        )
    }
}
