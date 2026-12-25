//! The rows and controls the settings pages are made of: cards with switches, sliders, choices
//! and level bars, in the same style as the About page.

use eframe::egui::{self, Align2, Color32, Rect, Response, Role, Sense, Shape, Stroke, StrokeKind, Ui, WidgetInfo, pos2, vec2};
use egui::emath::easing::cubic_out;
use std::ops::RangeInclusive;

use crate::about::{
    ACCENT, BLUE, BUTTON, ButtonLook, CARD, CARD_EDGE, DIM, HOVER_TIME, Icon, LINE, NARROW, ON_ACCENT, TEXT, apply_look, bold, button_in, button_width, focus_ring, font, full_row, hover_amount, icon,
    one_line,
};

const TRACK: Color32 = Color32::from_rgb(84, 84, 86);
/// Where the text of a row starts, to the right of its icon.
const INDENT: f32 = 53.0;
const EDGE: f32 = 17.0;

/// What a slider's number means.
#[derive(Clone, Copy)]
pub enum Unit {
    /// 1.0 is shown as 100%.
    Percent,
    /// The number itself, followed by this text.
    Plain(&'static str),
}

/// A title and a card. `add` fills the card with rows.
pub fn group(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Rows)) {
    ui.add_space(18.0);
    ui.label(egui::RichText::new(title).font(bold(15.0)).color(TEXT));
    ui.add_space(8.0);
    let back = ui.painter().add(Shape::Noop); // the card goes behind the rows, once its height is known
    let top = ui.cursor().min;
    let width = ui.available_width();
    add(&mut Rows { ui, count: 0 });
    let rect = Rect::from_min_max(top, pos2(top.x + width, ui.cursor().min.y));
    ui.painter().set(back, egui::epaint::RectShape::new(rect, 6.0, CARD, Stroke::new(1.0, CARD_EDGE), StrokeKind::Inside));
}

pub struct Rows<'a> {
    pub ui: &'a mut Ui,
    count: usize,
}

impl Rows<'_> {
    /// Makes room for a row, with a line above it (except the first) and a glow under the mouse.
    /// Returns its place and how much the mouse is on it, 0 to 1.
    fn start(&mut self, height: f32, name: &str) -> (Rect, f32) {
        let rect = full_row(self.ui, height);
        let hot = hover_amount(self.ui, self.ui.scope_id().with(("row", name)), self.ui.rect_contains_pointer(rect), name);
        let p = self.ui.painter();
        if self.count > 0 {
            p.hline(rect.left() + EDGE..=rect.right() - EDGE, rect.top(), Stroke::new(1.0, LINE));
        }
        p.rect_filled(rect.shrink(1.0), 5.0, Color32::from_white_alpha((9.0 * hot) as u8));
        self.count += 1;
        (rect, hot)
    }

    /// Icon, title and explanation. Returns the whole row and the place for its control, which is on
    /// the right, or below the text when a wide control doesn't fit there.
    fn row(&mut self, sign: Icon, title: &str, hint: &str, control: f32) -> (Rect, Rect) {
        let full = self.ui.available_width();
        let below = full < NARROW && control > 130.0;
        let text_w = full - INDENT - EDGE - if below { 0.0 } else { control + 22.0 };
        let body = self.ui.painter().layout(hint.into(), font(12.5), DIM, text_w);
        let text_h = 19.0 + if hint.is_empty() { 0.0 } else { body.size().y + 1.0 };
        let top_h = (text_h + 20.0).max(46.0);
        let (rect, hot) = self.start(top_h + if below { 38.0 } else { 0.0 }, title);
        let p = self.ui.painter();
        let mid = rect.top() + top_h * 0.5;
        icon(p, pos2(rect.left() + 26.0, mid), 19.0, sign, TEXT.lerp_to_gamma(ACCENT, hot));
        let top = mid - text_h * 0.5;
        one_line(p, pos2(rect.left() + INDENT, top + 9.0), title, font(14.0), TEXT, text_w);
        p.galley(pos2(rect.left() + INDENT, top + 20.0), body, DIM);
        let place = if below {
            Rect::from_min_size(pos2(rect.left() + INDENT, rect.top() + top_h - 5.0), vec2(control.min(full - INDENT - EDGE), 32.0))
        } else {
            Rect::from_min_size(pos2(rect.right() - EDGE - control, mid - 16.0), vec2(control, 32.0))
        };
        (rect, place)
    }

    /// An on/off switch. The whole row can be clicked.
    pub fn switch(&mut self, sign: Icon, title: &str, hint: &str, on: &mut bool) -> bool {
        let (row, place) = self.row(sign, title, hint, 40.0);
        let ui = &mut *self.ui;
        let resp = ui.interact(row, ui.scope_id().with(title), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.clicked() {
            *on = !*on;
        }
        resp.widget_info(|| WidgetInfo::selected(Role::Switch, true, *on, title));
        let k = ui.ctx().animate_bool_with_time_and_easing(resp.id.with("on"), *on, HOVER_TIME, cubic_out);
        let hot = ui.ctx().animate_bool_with_time_and_easing(resp.id.with("hot"), resp.hovered(), 0.12, cubic_out);
        let r = Rect::from_center_size(place.center(), vec2(40.0, 20.0));
        let p = ui.painter();
        p.rect(r, 10.0, Color32::from_rgb(33, 33, 33).lerp_to_gamma(ACCENT, k), Stroke::new(1.0, Color32::from_rgb(150, 150, 152).lerp_to_gamma(ACCENT, k)), StrokeKind::Inside);
        // The knob stretches a little on its way.
        let x = egui::lerp(r.left() + 10.0..=r.right() - 10.0, k);
        let size = vec2(12.0 + 2.0 * hot + 5.0 * (k * (1.0 - k) * 4.0), 12.0 + 2.0 * hot);
        p.rect_filled(Rect::from_center_size(pos2(x, r.center().y), size), size.y * 0.5, Color32::from_rgb(205, 205, 207).lerp_to_gamma(ON_ACCENT, k));
        focus_ring(p, &resp, r);
        resp.clicked()
    }

    /// A blue slider with its number next to it. The number can be dragged or typed over.
    pub fn slider(&mut self, sign: Icon, title: &str, hint: &str, v: &mut f32, range: RangeInclusive<f32>, unit: Unit) {
        let (_, place) = self.row(sign, title, hint, 268.0);
        let ui = &mut *self.ui;
        let (lo, hi) = (*range.start(), *range.end());
        let step = match unit {
            Unit::Percent => 0.01,
            Unit::Plain(_) if hi - lo > 1000.0 => 10.0,
            Unit::Plain(_) if hi >= 20.0 => 1.0,
            Unit::Plain(_) => 0.1,
        };
        let snap = |x: f32| ((x / step).round() * step).clamp(lo, hi);

        let bar = Rect::from_min_max(place.min + vec2(10.0, 0.0), pos2(place.right() - 80.0, place.bottom()));
        let resp = ui.interact(bar.expand2(vec2(10.0, 0.0)), ui.scope_id().with(title), Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::PointingHand);
        if let Some(mouse) = resp.interact_pointer_pos() {
            *v = snap(egui::remap_clamp(mouse.x, bar.x_range(), lo..=hi));
        }
        if resp.has_focus() {
            let arrows = egui::EventFilter { horizontal_arrows: true, ..Default::default() };
            ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, arrows));
            let presses = ui.input(|i| i.num_presses(egui::Key::ArrowRight) as f32 - i.num_presses(egui::Key::ArrowLeft) as f32);
            if presses != 0.0 {
                *v = snap(*v + presses * step.max((hi - lo) / 100.0));
            }
        }
        resp.widget_info(|| WidgetInfo::slider(true, f64::from(*v), title));

        let f = ((*v - lo) / (hi - lo)).clamp(0.0, 1.0);
        let f = ui.ctx().animate_value_with_time(resp.id.with("at"), f, 0.09);
        let hot = ui.ctx().animate_bool_with_time_and_easing(resp.id.with("hot"), resp.hovered() || resp.dragged(), 0.14, cubic_out);
        let (x, y) = (egui::lerp(bar.x_range().min..=bar.x_range().max, f), bar.center().y);
        let p = ui.painter();
        let line = |from: f32, to: f32, color: Color32| {
            p.rect_filled(Rect::from_min_max(pos2(from, y - 2.0), pos2(to, y + 2.0)), 2.0, color);
        };
        line(bar.left() - 8.0, bar.right() + 8.0, TRACK);
        line(bar.left() - 8.0, x, ACCENT);
        p.circle(pos2(x, y), 9.5, Color32::from_rgb(69, 69, 69), Stroke::new(1.0, Color32::from_rgb(50, 50, 50)));
        p.circle_filled(pos2(x, y), 5.0 + 1.6 * hot - if resp.dragged() { 1.8 } else { 0.0 }, ACCENT);
        focus_ring(p, &resp, Rect::from_center_size(pos2(x, y), vec2(20.0, 20.0)));

        let number = Rect::from_min_max(pos2(place.right() - 62.0, y - 13.0), pos2(place.right(), y + 13.0));
        let mut child = ui.new_child(egui::UiBuilder::new().id_salt((title, "number")).max_rect(number));
        let edit = match unit {
            Unit::Percent => egui::DragValue::new(v)
                .custom_formatter(|n, _| format!("{:.0}%", n * 100.0))
                .custom_parser(|s| s.trim().trim_end_matches('%').trim().parse::<f64>().ok().map(|n| n / 100.0)),
            Unit::Plain(after) => egui::DragValue::new(v)
                .custom_formatter(move |n, _| {
                    let digits = if n.fract().abs() < 0.005 || n >= 20.0 { 0 } else if n < 1.0 { 2 } else { 1 };
                    format!("{n:.digits$}{after}")
                })
                .custom_parser(move |s| s.trim().trim_end_matches(after.trim()).trim().parse().ok()),
        };
        child.add_sized(number.size(), edit.range(range).speed(step));
    }

    /// Buttons of which one is chosen; the blue plate slides to it. Returns the one clicked.
    pub fn choice(&mut self, sign: Icon, title: &str, hint: &str, chosen: Option<usize>, names: &[&str]) -> Option<usize> {
        let texts: Vec<_> = names.iter().map(|n| self.ui.painter().layout_no_wrap((*n).into(), font(13.5), TEXT)).collect();
        let sum: f32 = texts.iter().map(|g| g.size().x).sum();
        let room = self.ui.available_width() - INDENT - EDGE - 6.0;
        let pad = ((room - sum) / names.len() as f32).clamp(6.0, 24.0);
        let (_, place) = self.row(sign, title, hint, sum + pad * names.len() as f32 + 6.0);
        let ui = &mut *self.ui;
        let id = ui.scope_id().with(title);
        ui.painter().rect(place, 6.0, Color32::from_rgb(30, 30, 30), Stroke::new(1.0, LINE), StrokeKind::Inside);
        let plate = ui.painter().add(Shape::Noop);

        let mut clicked = None;
        let mut x = place.left() + 3.0;
        for (i, galley) in texts.into_iter().enumerate() {
            let r = Rect::from_min_size(pos2(x, place.top() + 3.0), vec2(galley.size().x + pad, place.height() - 6.0));
            x = r.right();
            let resp = ui.interact(r, id.with(i), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            let on = chosen == Some(i);
            resp.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, on, names[i]));
            if resp.clicked() {
                clicked = Some(i);
            }
            let k = ui.ctx().animate_bool_with_time_and_easing(resp.id.with("on"), on, HOVER_TIME, cubic_out);
            let hot = ui.ctx().animate_bool_with_time_and_easing(resp.id.with("hot"), resp.hovered() && !on, 0.12, cubic_out);
            if on {
                let left = ui.ctx().animate_value_with_time(id.with("left"), r.left() - place.left(), 0.16) + place.left();
                let width = ui.ctx().animate_value_with_time(id.with("width"), r.width(), 0.16);
                let at = Rect::from_min_size(pos2(left, r.top()), vec2(width, r.height()));
                ui.painter().set(plate, Shape::rect_filled(at, 4.0, ACCENT));
            }
            let p = ui.painter();
            p.rect_filled(r, 4.0, Color32::from_white_alpha((16.0 * hot) as u8));
            let ink = Color32::from_rgb(205, 205, 207).lerp_to_gamma(TEXT, hot).lerp_to_gamma(ON_ACCENT, k);
            p.galley_with_override_text_color(r.center() - galley.size() * 0.5, galley, ink);
            focus_ring(p, &resp, r);
        }
        clicked
    }

    /// A row with one button.
    pub fn action(&mut self, sign: Icon, title: &str, hint: &str, text: &str, look: ButtonLook) -> bool {
        let width = button_width(self.ui, text, false).max(96.0);
        let (_, place) = self.row(sign, title, hint, width);
        button_in(self.ui, place, (title, "action"), text, None, look)
    }

    /// Ready-made colors to click, and a button for any other color.
    pub fn colors(&mut self, sign: Icon, title: &str, hint: &str, v: &mut Color32, ready: &[(Color32, &str)]) {
        const STEP: f32 = 29.0;
        let (_, place) = self.row(sign, title, hint, ready.len() as f32 * STEP + 52.0);
        let ui = &mut *self.ui;
        for (i, (color, name)) in ready.iter().enumerate() {
            let at = pos2(place.left() + STEP * (i as f32 + 0.5), place.center().y);
            let resp = ui.interact(Rect::from_center_size(at, vec2(STEP, 30.0)), ui.scope_id().with((title, i)), Sense::click());
            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(*name);
            let on = *v == *color;
            resp.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, on, *name));
            if resp.clicked() {
                *v = *color;
            }
            let k = ui.ctx().animate_bool_with_time_and_easing(resp.id.with("on"), on, HOVER_TIME, cubic_out);
            let hot = ui.ctx().animate_bool_with_time_and_easing(resp.id.with("hot"), resp.hovered(), 0.12, cubic_out);
            let p = ui.painter();
            p.circle_filled(at, 8.5 + 1.5 * hot, *color);
            p.circle_stroke(at, 8.5 + 3.5 * k, Stroke::new(1.8, TEXT.gamma_multiply(k)));
            focus_ring(p, &resp, Rect::from_center_size(at, vec2(24.0, 24.0)));
        }
        let rest = Rect::from_min_max(pos2(place.right() - 44.0, place.center().y - 11.0), pos2(place.right(), place.center().y + 11.0));
        let mut child = ui.new_child(egui::UiBuilder::new().id_salt((title, "any")).max_rect(rest));
        child.spacing_mut().interact_size = rest.size();
        child.color_edit_button_srgba(v).on_hover_text("Any color");
    }

    /// A drop-down list of (value, text).
    pub fn list(&mut self, sign: Icon, title: &str, hint: &str, v: &mut String, options: &[(String, String)]) {
        let (_, place) = self.row(sign, title, hint, 268.0);
        let current = options.iter().find(|o| o.0.eq_ignore_ascii_case(v)).map_or(v.clone(), |o| o.1.clone());
        let mut child = self.ui.new_child(egui::UiBuilder::new().id_salt((title, "list")).max_rect(place));
        child.spacing_mut().interact_size.y = 32.0;
        egui::ComboBox::from_id_salt(title).selected_text(current).width(place.width()).truncate().show_ui(&mut child, |ui| {
            apply_look(ui);
            for (value, text) in options {
                ui.selectable_value(v, value.clone(), text);
            }
        });
    }

    /// A box to type in. Returns true when the text changed.
    pub fn text(&mut self, sign: Icon, title: &str, hint: &str, v: &mut String, empty: &str) -> bool {
        let (_, place) = self.row(sign, title, hint, 268.0);
        let mut child = self.ui.new_child(egui::UiBuilder::new().id_salt((title, "text")).max_rect(place));
        let edit = egui::TextEdit::singleline(v).hint_text(empty).font(font(14.0)).margin(egui::Margin::symmetric(10, 7)).char_limit(60);
        let resp = child.add_sized(place.size(), edit);
        resp.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, title));
        resp.changed()
    }

    /// One line of a list to pick from. Returns true when it was clicked.
    pub fn pick(&mut self, text: &str) -> bool {
        let (rect, hot) = self.start(36.0, text);
        let resp = self.ui.interact(rect, self.ui.scope_id().with((text, "pick")), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, text));
        let p = self.ui.painter();
        one_line(p, pos2(rect.left() + INDENT, rect.center().y), text, font(14.0), TEXT.lerp_to_gamma(ACCENT, hot), rect.width() - INDENT - EDGE);
        focus_ring(p, &resp, rect.shrink(2.0));
        resp.clicked()
    }

    /// A quiet line of text.
    pub fn note(&mut self, text: &str) {
        let (rect, _) = self.start(36.0, text);
        one_line(self.ui.painter(), pos2(rect.left() + INDENT, rect.center().y), text, font(13.0), DIM, rect.width() - INDENT - EDGE);
    }

    /// A name and a value to read. A value that doesn't fit is shown in full under the mouse.
    pub fn fact(&mut self, sign: Icon, title: &str, value: &str) {
        let (rect, hot) = self.start(41.0, title);
        let y = rect.center().y;
        let p = self.ui.painter();
        icon(p, pos2(rect.left() + 26.0, y), 18.0, sign, TEXT.lerp_to_gamma(ACCENT, hot));
        one_line(p, pos2(rect.left() + INDENT, y), title, font(14.0), TEXT, 132.0);
        let x = rect.left() + 190.0;
        let room = rect.right() - EDGE - x;
        let used = one_line(p, pos2(x, y), value, font(13.0), DIM, room);
        if used > room - 12.0 {
            self.ui.interact(rect, self.ui.scope_id().with((title, "fact")), Sense::hover()).on_hover_text(value);
        }
    }

    /// A level bar with a title and a value above it.
    pub fn meter(&mut self, sign: Icon, title: &str, value: &str, fraction: f32, color: Color32) {
        let (rect, _) = self.start(58.0, title);
        let id = self.ui.scope_id().with((title, "meter"));
        let f = glide(self.ui, id, fraction.clamp(0.0, 1.0));
        let p = self.ui.painter();
        icon(p, pos2(rect.left() + 26.0, rect.center().y), 19.0, sign, color);
        let (left, right) = (rect.left() + INDENT, rect.right() - EDGE);
        let v = p.text(pos2(right, rect.top() + 20.0), Align2::RIGHT_CENTER, value, font(13.0), DIM);
        one_line(p, pos2(left, rect.top() + 20.0), title, font(14.0), TEXT, v.left() - left - 10.0);
        let bar = Rect::from_min_max(pos2(left, rect.top() + 37.0), pos2(right, rect.top() + 44.0));
        p.rect_filled(bar, 3.5, Color32::from_rgb(58, 58, 60));
        p.rect_filled(bar.with_max_x(left + (bar.width() * f).max(7.0)), 3.5, color);
    }

    /// A small table: the first column is wide, the others are aligned to the right.
    pub fn table(&mut self, head: [&str; 3], lines: impl Iterator<Item = [String; 3]>) {
        let mut line = |cells: [&str; 3], first: bool| {
            let (rect, _) = self.start(if first { 32.0 } else { 35.0 }, cells[0]);
            let ink = if first { DIM } else { TEXT };
            let size = if first { 12.0 } else { 13.5 };
            let (y, right) = (rect.center().y, rect.right() - EDGE);
            let p = self.ui.painter();
            one_line(p, pos2(rect.left() + EDGE, y), cells[0], font(size), ink, rect.width() - 220.0);
            p.text(pos2(right - 100.0, y), Align2::RIGHT_CENTER, cells[1], font(size), ink);
            p.text(pos2(right, y), Align2::RIGHT_CENTER, cells[2], font(size), ink);
        };
        line(head, true);
        for l in lines {
            line([&l[0], &l[1], &l[2]], false);
        }
    }

    /// The CPU scale with a colored zone for each mood and a pointer at the current load.
    pub fn mood_scale(&mut self, cpu: f32, zones: [(f32, Color32, &str); 4]) {
        let (rect, _) = self.start(92.0, "mood scale");
        let id = self.ui.scope_id().with("mood-scale");
        let cpu = glide(self.ui, id, cpu.clamp(0.0, 100.0));
        let p = self.ui.painter();
        let bar = Rect::from_min_max(pos2(rect.left() + EDGE, rect.top() + 40.0), pos2(rect.right() - EDGE, rect.top() + 52.0));
        let x = |v: f32| bar.left() + bar.width() * v / 100.0;
        for (i, (from, color, name)) in zones.iter().enumerate() {
            let to = zones.get(i + 1).map_or(100.0, |z| z.0);
            let here = cpu >= *from && (cpu < to || i == 3);
            let zone = Rect::from_min_max(pos2(x(*from) + 1.0, bar.top()), pos2((x(to) - 1.0).max(x(*from) + 2.0), bar.bottom()));
            p.rect_filled(zone, 4.0, color.gamma_multiply(if here { 1.0 } else { 0.42 }));
            let text = p.layout_no_wrap((*name).into(), font(12.0), if here { TEXT } else { DIM });
            if text.size().x < zone.width() {
                p.galley(pos2(zone.center().x - text.size().x * 0.5, bar.bottom() + 8.0), text, TEXT);
            }
        }
        let at = x(cpu);
        p.add(Shape::convex_polygon(vec![pos2(at - 5.5, bar.top() - 10.0), pos2(at + 5.5, bar.top() - 10.0), pos2(at, bar.top() - 2.5)], TEXT, Stroke::NONE));
        let label = p.layout_no_wrap(format!("CPU {cpu:.0}%"), font(12.5), TEXT);
        let left = (at - label.size().x * 0.5).clamp(bar.left(), bar.right() - label.size().x);
        p.galley(pos2(left, bar.top() - 27.0), label, TEXT);
    }
}

/// Moves smoothly towards a value that changes every second. egui's own animations ask for the
/// highest frame rate while they run, which would be all the time here; Byte's normal rate is enough.
fn glide(ui: &Ui, id: egui::Id, target: f32) -> f32 {
    let dt = ui.input(|i| i.unstable_dt).min(0.25);
    let shown = ui.data(|d| d.get_temp::<f32>(id)).unwrap_or(target);
    let shown = shown + (target - shown) * (1.0 - (-7.0 * dt).exp());
    ui.data_mut(|d| d.insert_temp(id, shown));
    shown
}

/// A plain button for the footer; returns its response so a tooltip can be added.
pub fn small_button(ui: &mut Ui, text: &str) -> Response {
    let galley = ui.painter().layout_no_wrap(text.into(), font(13.0), TEXT);
    let (rect, resp) = ui.allocate_exact_size(galley.size() + vec2(22.0, 11.0), Sense::click());
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, text));
    let hot = hover_amount(ui, resp.id, resp.hovered(), text);
    let p = ui.painter();
    p.rect_filled(rect, 4.0, BUTTON.lerp_to_gamma(BLUE.over, 0.28 * hot));
    p.galley(rect.center() - galley.size() * 0.5, galley, TEXT);
    focus_ring(p, &resp, rect);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Key, Modifiers, PointerButton, Pos2};

    /// Shows one card with one row over and over, feeding it one list of events per frame.
    fn play(frames: Vec<Vec<Event>>, mut add: impl FnMut(&mut Rows)) {
        let ctx = egui::Context::default();
        crate::about::add_fonts(&ctx);
        let mut time = 0.0;
        for events in [vec![], vec![]].into_iter().chain(frames).chain([vec![], vec![]]) {
            time += 0.1;
            let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, vec2(752.0, 300.0)));
            let input = egui::RawInput { events, time: Some(time), screen_rect, ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| {
                ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                group(ui, "Test", &mut add);
            });
            out.textures_delta.clear(); // nothing is drawn here
        }
    }

    fn button(at: Pos2, pressed: bool) -> Event {
        Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }
    }

    fn click(x: f32, y: f32) -> Vec<Vec<Event>> {
        let at = pos2(x, y);
        vec![vec![Event::PointerMoved(at)], vec![button(at, true)], vec![button(at, false)]]
    }

    fn key(key: Key) -> Vec<Event> {
        vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]
    }

    #[test]
    fn switch_flips_from_anywhere_on_the_row() {
        for x in [100.0, 715.0] {
            let mut on = false;
            play(click(x, 75.0), |r| {
                r.switch(Icon::Eye, "Eyes", "A hint.", &mut on);
            });
            assert!(on, "clicked at {x}");
        }
    }

    #[test]
    fn switch_works_with_the_keyboard() {
        let mut on = true;
        play(vec![key(Key::Tab), key(Key::Space)], |r| {
            r.switch(Icon::Eye, "Eyes", "A hint.", &mut on);
        });
        assert!(!on);
    }

    #[test]
    fn slider_follows_the_mouse_and_stays_in_range() {
        let mut v = 1.0;
        let to = |x: f32| {
            let (a, b) = (pos2(520.0, 75.0), pos2(x, 75.0));
            vec![vec![Event::PointerMoved(a)], vec![button(a, true)], vec![Event::PointerMoved(b)], vec![button(b, false)]]
        };
        play(to(2000.0), |r| r.slider(Icon::Resize, "Size", "", &mut v, 0.5..=2.5, Unit::Percent));
        assert_eq!(v, 2.5);
        play(to(0.0), |r| r.slider(Icon::Resize, "Size", "", &mut v, 0.5..=2.5, Unit::Percent));
        assert_eq!(v, 0.5);
        play(to(560.0), |r| r.slider(Icon::Resize, "Size", "", &mut v, 0.5..=2.5, Unit::Percent));
        assert!(v > 0.5 && v < 2.5, "{v}");
    }

    #[test]
    fn slider_moves_with_the_arrow_keys() {
        let mut v = 50.0;
        play(vec![key(Key::Tab), key(Key::ArrowRight), key(Key::ArrowRight), key(Key::ArrowLeft)], |r| r.slider(Icon::Chip, "Busy", "", &mut v, 0.0..=100.0, Unit::Plain("%")));
        assert_eq!(v, 51.0);
    }

    #[test]
    fn slider_leaves_an_untouched_value_alone() {
        let mut v = 0.333;
        play(vec![], |r| r.slider(Icon::Clock, "Nap", "", &mut v, 0.25..=60.0, Unit::Plain(" min")));
        assert_eq!(v, 0.333);
    }

    #[test]
    fn choice_reports_the_clicked_name() {
        let mut picked = None;
        play(click(712.0, 75.0), |r| picked = r.choice(Icon::Chat, "Talk", "", Some(0), &["Silent", "Quiet", "Chatty"]).or(picked));
        assert_eq!(picked, Some(2));
    }

    #[test]
    fn button_and_colors_can_be_clicked() {
        let mut pressed = false;
        play(click(700.0, 75.0), |r| pressed |= r.action(Icon::Folder, "Folder", "", "Open", crate::about::GRAY));
        assert!(pressed);
        let ready = [(Color32::RED, "Red"), (Color32::GREEN, "Green")];
        let mut color = Color32::BLUE;
        // Two colors of 29 points each and 52 for the button, up to the right edge of the row.
        play(click(752.0 - EDGE - 52.0 - 14.5, 75.0), |r| r.colors(Icon::Smile, "Color", "", &mut color, &ready));
        assert_eq!(color, Color32::GREEN);
    }
}
