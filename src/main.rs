use eframe::egui::{self, Color32, FontId, Key, Pos2, RichText, Sense, Stroke, TextEdit, Vec2};
use std::{fs, path::PathBuf};

const BG: Color32 = Color32::from_rgb(39, 39, 39);
const BAR: Color32 = Color32::from_rgb(31, 31, 31);
const FG: Color32 = Color32::from_rgb(210, 210, 210);
const ACCENT: Color32 = Color32::from_rgb(90, 190, 220);

#[derive(Clone, Copy)]
enum Glyph { App, Left, Right, Plus, Close, Dot, Minimize, Maximize, Restore, List, Link, Table, Clear, Sparkle, Megaphone, Person, Gear, Down, Check }

fn draw_glyph(painter: &egui::Painter, rect: egui::Rect, glyph: Glyph, c: Color32) {
    let s = Stroke::new(1.35, c);
    let center = rect.center();
    let r = rect.width().min(rect.height()) * 0.28;
    let line = |a: Pos2, b: Pos2| painter.line_segment([a, b], s);
    match glyph {
        Glyph::App => {
            let page = egui::Rect::from_center_size(center, Vec2::new(r*1.35, r*1.6));
            painter.rect_stroke(page, 2.0, Stroke::new(1.3, ACCENT));
            for y in [-0.35, 0.0, 0.35] { line(Pos2::new(center.x-r*0.35, center.y+r*y), Pos2::new(center.x+r*0.35, center.y+r*y)); }
        }
        Glyph::Left | Glyph::Right => {
            let direction = if matches!(glyph, Glyph::Left) { -1.0 } else { 1.0 };
            line(Pos2::new(center.x+direction*r*0.5, center.y-r*0.65), Pos2::new(center.x-direction*r*0.35, center.y));
            line(Pos2::new(center.x-direction*r*0.35, center.y), Pos2::new(center.x+direction*r*0.5, center.y+r*0.65));
        }
        Glyph::Plus => { line(Pos2::new(center.x-r*0.7,center.y),Pos2::new(center.x+r*0.7,center.y)); line(Pos2::new(center.x,center.y-r*0.7),Pos2::new(center.x,center.y+r*0.7)); }
        Glyph::Close => { line(Pos2::new(center.x-r*0.55,center.y-r*0.55),Pos2::new(center.x+r*0.55,center.y+r*0.55)); line(Pos2::new(center.x+r*0.55,center.y-r*0.55),Pos2::new(center.x-r*0.55,center.y+r*0.55)); }
        Glyph::Dot => { painter.circle_filled(center, r*0.20, c); }
        Glyph::Minimize => { line(Pos2::new(center.x-r*0.65,center.y+r*0.3),Pos2::new(center.x+r*0.65,center.y+r*0.3)); },
        Glyph::Maximize => { painter.rect_stroke(egui::Rect::from_center_size(center,Vec2::splat(r*1.25)),1.0,s); }
        Glyph::Restore => { painter.rect_stroke(egui::Rect::from_min_size(Pos2::new(center.x-r*0.45,center.y-r*0.45),Vec2::splat(r)),1.0,s); painter.rect_stroke(egui::Rect::from_min_size(Pos2::new(center.x-r*0.1,center.y-r*0.1),Vec2::splat(r)),1.0,s); }
        Glyph::List => { for y in [-0.55,0.0,0.55] { painter.circle_filled(Pos2::new(center.x-r*0.65,center.y+r*y),1.2,c); line(Pos2::new(center.x-r*0.35,center.y+r*y),Pos2::new(center.x+r*0.65,center.y+r*y)); } }
        Glyph::Link => { painter.circle_stroke(Pos2::new(center.x-r*0.27,center.y),r*0.44,s); painter.circle_stroke(Pos2::new(center.x+r*0.27,center.y),r*0.44,s); line(Pos2::new(center.x-r*0.23,center.y),Pos2::new(center.x+r*0.23,center.y)); }
        Glyph::Table => { for i in 0..4 { let t = -r + 2.0*r*i as f32/3.0; line(Pos2::new(center.x-r,center.y+t),Pos2::new(center.x+r,center.y+t)); line(Pos2::new(center.x+t,center.y-r),Pos2::new(center.x+t,center.y+r)); } }
        Glyph::Clear => { painter.text(Pos2::new(rect.left()+r*0.1,center.y),egui::Align2::LEFT_CENTER,"A",FontId::proportional(r*1.1),c); painter.text(Pos2::new(rect.left()+r*0.85,center.y),egui::Align2::LEFT_CENTER,"b",FontId::proportional(r*0.9),c); line(Pos2::new(center.x-r*0.75,center.y+r*0.75),Pos2::new(center.x+r*0.75,center.y-r*0.75)); }
        Glyph::Sparkle => { let a=Pos2::new(center.x,center.y-r*0.8); let b=Pos2::new(center.x,center.y+r*0.8); let d=Pos2::new(center.x-r*0.8,center.y); let e=Pos2::new(center.x+r*0.8,center.y); line(a,b);line(d,e);line(Pos2::new(center.x+r*0.55,center.y+r*0.5),Pos2::new(center.x+r*0.9,center.y+r*0.85)); }
        Glyph::Megaphone => { let a=Pos2::new(center.x-r*0.55,center.y-r*0.25); let b=Pos2::new(center.x+r*0.15,center.y-r*0.55); let d=Pos2::new(center.x+r*0.15,center.y+r*0.55); let e=Pos2::new(center.x-r*0.55,center.y+r*0.25); line(a,b);line(b,d);line(d,e);line(e,a);line(Pos2::new(center.x-r*0.55,center.y),Pos2::new(center.x-r*0.85,center.y));line(Pos2::new(center.x-r*0.3,center.y+r*0.35),Pos2::new(center.x-r*0.1,center.y+r*0.8)); }
        Glyph::Person => { painter.circle_stroke(Pos2::new(center.x,center.y-r*0.35),r*0.28,s); let points=(0..=12).map(|i| { let a=std::f32::consts::PI+std::f32::consts::PI*i as f32/12.0; Pos2::new(center.x+a.cos()*r*0.72,center.y+a.sin()*r*0.72) }).collect::<Vec<_>>(); painter.add(egui::Shape::line(points,s)); }
        Glyph::Gear => { painter.circle_stroke(center,r*0.52,s); painter.circle_stroke(center,r*0.2,s); for i in 0..8 { let a=std::f32::consts::TAU*i as f32/8.0; line(Pos2::new(center.x+a.cos()*r*0.62,center.y+a.sin()*r*0.62),Pos2::new(center.x+a.cos()*r*0.88,center.y+a.sin()*r*0.88)); } }
        Glyph::Down => { line(Pos2::new(center.x-r*0.5,center.y-r*0.2),center+Vec2::new(0.0,r*0.3)); line(center+Vec2::new(0.0,r*0.3),Pos2::new(center.x+r*0.5,center.y-r*0.2)); }
        Glyph::Check => { line(Pos2::new(center.x-r*0.7,center.y),Pos2::new(center.x-r*0.2,center.y+r*0.5)); line(Pos2::new(center.x-r*0.2,center.y+r*0.5),Pos2::new(center.x+r*0.75,center.y-r*0.55)); }
    }
}

fn icon_button(ui: &mut egui::Ui, glyph: Glyph, size: f32, hint: &str) -> egui::Response {
    let (rect, mut response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    if !hint.is_empty() { response = response.on_hover_text(hint); }
    if response.hovered() {
        let fill = if matches!(glyph, Glyph::Close) && hint == "Close window" { Color32::from_rgb(196, 43, 28) } else { Color32::from_rgb(54, 54, 54) };
        ui.painter().rect_filled(rect, 4.0, fill);
    }
    draw_glyph(ui.painter(), rect.shrink(5.0), glyph, if response.enabled() { Color32::from_rgb(225, 225, 225) } else { Color32::from_rgb(114, 114, 114) });
    response
}

#[derive(Clone)]
struct Document {
    title: String,
    text: String,
    path: Option<PathBuf>,
    saved_text: String,
}
impl Document {
    fn new() -> Self { Self { title: "Untitled".into(), text: String::new(), path: None, saved_text: String::new() } }
    fn dirty(&self) -> bool { self.text != self.saved_text }
}

struct Notepad {
    docs: Vec<Document>, active: usize,
    zoom: f32,
    status: String,
    show_about: bool,
    show_link: bool,
    link_display: String,
    link_address: String,
    show_status_bar: bool,
    word_wrap: bool,
    tab_scroll: f32,
    caret_line: usize,
    caret_col: usize,
}
impl Default for Notepad {
    fn default() -> Self { Self { docs: vec![Document::new()], active: 0, zoom: 1.0, status: String::new(), show_about: false, show_link: false, link_display: String::new(), link_address: String::new(), show_status_bar: true, word_wrap: true, tab_scroll: 0.0, caret_line: 1, caret_col: 1 } }
}
impl Notepad {
    fn new_tab(&mut self) { self.docs.push(Document::new()); self.active = self.docs.len() - 1; }
    fn open(&mut self) {
        if let Some(path) = rfd::FileDialog::new().pick_file() {
            match fs::read_to_string(&path) {
                Ok(text) => {
                    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("Document").to_owned();
                    self.docs.push(Document { title: name, text: text.clone(), path: Some(path), saved_text: text });
                    self.active = self.docs.len() - 1;
                    self.status = "File opened".into();
                }
                Err(error) => self.status = format!("Could not open file: {error}"),
            }
        }
    }
    fn save(&mut self, save_as: bool) {
        let doc = &mut self.docs[self.active];
        let path = if save_as || doc.path.is_none() { rfd::FileDialog::new().set_file_name(&doc.title).save_file() } else { doc.path.clone() };
        if let Some(path) = path {
            match fs::write(&path, &doc.text) {
                Ok(()) => {
                    doc.title = path.file_name().and_then(|n| n.to_str()).unwrap_or("Document").to_owned();
                    doc.path = Some(path);
                    doc.saved_text = doc.text.clone();
                    self.status = "File saved".into();
                }
                Err(error) => self.status = format!("Could not save file: {error}"),
            }
        }
    }
    fn close_active(&mut self) {
        if self.docs[self.active].dirty() {
            self.status = "Tab has unsaved changes; save it before closing".into();
            return;
        }
        if self.docs.len() == 1 { self.docs[0] = Document::new(); }
        else { self.docs.remove(self.active); self.active = self.active.min(self.docs.len()-1); }
    }
}
impl eframe::App for Notepad {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = BAR;
        visuals.widgets.inactive.bg_fill = Color32::TRANSPARENT;
        visuals.widgets.inactive.bg_stroke = egui::Stroke::NONE;
        visuals.widgets.hovered.bg_fill = Color32::from_rgb(54, 54, 54);
        visuals.widgets.hovered.bg_stroke = egui::Stroke::NONE;
        visuals.widgets.active.bg_fill = Color32::from_rgb(63, 63, 63);
        visuals.widgets.active.bg_stroke = egui::Stroke::NONE;
        visuals.widgets.open.bg_fill = Color32::from_rgb(63, 63, 63);
        visuals.widgets.open.bg_stroke = egui::Stroke::NONE;
        ctx.set_visuals(visuals);
        if ctx.input(|i| i.key_pressed(Key::Escape)) { self.show_link = false; }
        ctx.style_mut(|style| {
            style.spacing.item_spacing = Vec2::new(5.0, 4.0);
            style.spacing.button_padding = Vec2::new(6.0, 3.0);
        });
        let ctrl = ctx.input(|i| i.modifiers.command);
        if ctrl && ctx.input(|i| i.key_pressed(Key::N)) { self.new_tab(); }
        if ctrl && ctx.input(|i| i.key_pressed(Key::O)) { self.open(); }
        if ctrl && ctx.input(|i| i.key_pressed(Key::S)) { self.save(false); }
        if ctrl && ctx.input(|i| i.key_pressed(Key::W)) { self.close_active(); }
        if ctrl && ctx.input(|i| i.key_pressed(Key::Equals)) { self.zoom = (self.zoom + 0.1).min(2.0); }
        if ctrl && ctx.input(|i| i.key_pressed(Key::Minus)) { self.zoom = (self.zoom - 0.1).max(0.6); }
        if ctrl && ctx.input(|i| i.key_pressed(Key::Num0)) { self.zoom = 1.0; }

        egui::TopBottomPanel::top("tabs").exact_height(38.0).frame(egui::Frame::none().fill(BAR)).show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                icon_button(ui, Glyph::App, 22.0, "Custom Notepad");
                if icon_button(ui, Glyph::Left, 34.0, "Scroll tabs left").clicked() { self.tab_scroll = (self.tab_scroll - 180.0).max(0.0); }
                let strip_width = (ui.available_width() - 92.0).max(80.0);
                egui::ScrollArea::horizontal().id_salt("tab-strip").max_width(strip_width).max_height(32.0).horizontal_scroll_offset(self.tab_scroll).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        for idx in 0..self.docs.len() {
                            let doc = &self.docs[idx];
                            let title = if doc.path.is_none() && !doc.text.trim().is_empty() {
                                doc.text.lines().next().unwrap_or("Untitled").chars().take(6).collect::<String>()
                            } else { doc.title.chars().take(6).collect::<String>() };
                            let mut tab = egui::Button::new(RichText::new(title).size(12.5)).stroke(Stroke::NONE);
                            if idx == self.active { tab = tab.fill(Color32::from_rgb(39, 39, 39)); }
                            let response = ui.add(tab);
                            if response.clicked() { self.active = idx; }
                            if idx == self.active { icon_button(ui, Glyph::Close, 18.0, "Close tab"); }
                            else if doc.dirty() { icon_button(ui, Glyph::Dot, 12.0, "Unsaved changes"); }
                            if response.middle_clicked() && self.docs.len() > 1 {
                                if self.docs[idx].dirty() { self.status = "Tab has unsaved changes; save it before closing".into(); }
                                else { self.docs.remove(idx); self.active = self.active.min(self.docs.len()-1); }
                                break;
                            }
                        }
                    });
                });
                if icon_button(ui, Glyph::Right, 34.0, "Scroll tabs right").clicked() { self.tab_scroll += 180.0; }
                if icon_button(ui, Glyph::Plus, 34.0, "New tab").clicked() { self.new_tab(); }
                let drag_width = (ui.available_width() - 145.0).max(0.0);
                let drag = ui.allocate_response(Vec2::new(drag_width, 34.0), Sense::click_and_drag());
                if drag.drag_started() { ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag); }
                if drag.double_clicked() {
                    let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
                }
                if icon_button(ui, Glyph::Minimize, 42.0, "Minimize window").clicked() { ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true)); }
                let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                if icon_button(ui, if maximized { Glyph::Restore } else { Glyph::Maximize }, 42.0, "Maximize or restore window").clicked() { ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized)); }
                if icon_button(ui, Glyph::Close, 42.0, "Close window").clicked() { ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
            });
        });
        egui::TopBottomPanel::top("ribbon").exact_height(40.0).frame(egui::Frame::none().fill(BG)).show(ctx, |ui| {
            let has_text = !self.docs[self.active].text.is_empty();
            ui.horizontal_centered(|ui| {
                ui.menu_button("File", |ui| {
                    if ui.button("New tab                                      Ctrl+N").clicked() { self.new_tab(); ui.close_menu(); }
                    ui.add_enabled(false, egui::Button::new("New window                           Ctrl+Shift+N"));
                    ui.add_enabled(false, egui::Button::new("New Markdown tab"));
                    if ui.button("Open                                          Ctrl+O").clicked() { self.open(); ui.close_menu(); }
                    ui.menu_button("Recent", |ui| { ui.label("No recent files"); ui.separator(); ui.button("Clear list"); });
                    if ui.button("Save                                          Ctrl+S").clicked() { self.save(false); ui.close_menu(); }
                    if ui.button("Save as                                   Ctrl+Shift+S").clicked() { self.save(true); ui.close_menu(); }
                    ui.add_enabled(false, egui::Button::new("Save all                                  Ctrl+Alt+S"));
                    ui.separator();
                    ui.add_enabled(false, egui::Button::new("Page setup"));
                    ui.add_enabled(false, egui::Button::new("Print                                          Ctrl+P"));
                    ui.separator();
                    if ui.button("Close tab                                 Ctrl+W").clicked() { self.close_active(); ui.close_menu(); }
                    ui.add_enabled(false, egui::Button::new("Close window                        Ctrl+Shift+W"));
                    if ui.button("Exit").clicked() { ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
                });
                ui.menu_button("Edit", |ui| {
                    ui.add_enabled(has_text, egui::Button::new("Undo                                          Ctrl+Z"));
                    ui.add_enabled(false, egui::Button::new("Cut                                            Ctrl+X"));
                    ui.add_enabled(false, egui::Button::new("Copy                                         Ctrl+C"));
                    ui.button("Paste                                        Ctrl+V");
                    ui.add_enabled(false, egui::Button::new("Delete                                             Del"));
                    ui.separator();
                    ui.button("Clear formatting").on_hover_text("Clear formatting");
                    ui.separator();
                    ui.add_enabled(false, egui::Button::new("Search with Bing                   Ctrl+E"));
                    ui.add_enabled(has_text, egui::Button::new("Find                                            Ctrl+F"));
                    ui.add_enabled(has_text, egui::Button::new("Find next                                              F3"));
                    ui.add_enabled(has_text, egui::Button::new("Find previous                                Shift+F3"));
                    ui.add_enabled(has_text, egui::Button::new("Replace                                      Ctrl+H"));
                    ui.button("Go to                                         Ctrl+G");
                    ui.button("Select all                                  Ctrl+A");
                    ui.button("Time/Date                                          F5");
                    ui.separator();
                    ui.button("Font");
                });
                ui.menu_button("View", |ui| {
                    ui.menu_button("Zoom", |ui| {
                        if ui.button("Zoom in                                      Ctrl++").clicked() { self.zoom = (self.zoom + 0.1).min(2.0); }
                        if ui.button("Zoom out                                  Ctrl+-").clicked() { self.zoom = (self.zoom - 0.1).max(0.6); }
                        if ui.button("Restore default zoom                   Ctrl+0").clicked() { self.zoom = 1.0; }
                    });
                    ui.horizontal(|ui| {
                        let (rect, _) = ui.allocate_exact_size(Vec2::new(16.0, 16.0), Sense::hover());
                        if self.show_status_bar { draw_glyph(ui.painter(), rect, Glyph::Check, FG); }
                        if ui.selectable_label(false, "Status bar").clicked() { self.show_status_bar = !self.show_status_bar; }
                    });
                    ui.horizontal(|ui| {
                        let (rect, _) = ui.allocate_exact_size(Vec2::new(16.0, 16.0), Sense::hover());
                        if self.word_wrap { draw_glyph(ui.painter(), rect, Glyph::Check, FG); }
                        if ui.selectable_label(false, "Word wrap").clicked() { self.word_wrap = !self.word_wrap; }
                    });
                    ui.menu_button("Markdown", |ui| { ui.label("Markdown options are not specified in this phase."); });
                });
                ui.separator();
                ui.add_space((ui.available_width() * 0.22).max(52.0));
                ui.menu_button("H1", |ui| {
                    for item in ["Title", "Subtitle", "Heading", "Subheading", "Section", "Subsection", "Body"] {
                        ui.horizontal(|ui| {
                            let (bar, _) = ui.allocate_exact_size(Vec2::new(3.0, 20.0), Sense::hover());
                            if item == "Body" { ui.painter().rect_filled(bar, 1.0, Color32::from_rgb(168,85,247)); }
                            if ui.selectable_label(item == "Body", item).clicked() { ui.close_menu(); }
                        });
                    }
                });
                icon_button(ui, Glyph::Down, 18.0, "Heading style");
                let list_menu = ui.menu_button("  ", |ui| {
                    ui.button("Bulleted list"); ui.button("Numbered list");
                    ui.separator(); ui.add_enabled(false, egui::Button::new("Increase indent")); ui.add_enabled(false, egui::Button::new("Decrease indent"));
                });
                draw_glyph(ui.painter(), list_menu.response.rect.shrink(5.0), Glyph::List, Color32::from_rgb(225,225,225));
                icon_button(ui, Glyph::Down, 18.0, "List options");
                ui.separator();
                ui.button(RichText::new("B").strong()).on_hover_text("Bold");
                ui.button(RichText::new("I").italics()).on_hover_text("Italic");
                let strike = ui.button("S").on_hover_text("Strikethrough");
                ui.painter().line_segment([Pos2::new(strike.rect.left()+5.0,strike.rect.center().y),Pos2::new(strike.rect.right()-5.0,strike.rect.center().y)],Stroke::new(1.1_f32,FG));
                if icon_button(ui, Glyph::Link, 28.0, "Link").clicked() { self.show_link = true; self.link_display.clear(); self.link_address.clear(); ctx.memory_mut(|m| m.request_focus(egui::Id::new("link-display"))); }
                let table_menu = ui.menu_button("  ", |ui| {
                    ui.label("Insert table");
                    for row in 0..5 { ui.horizontal(|ui| { for col in 0..5 { ui.add_sized(Vec2::splat(22.0), egui::Button::new(" ").stroke(Stroke::new(1.0_f32, Color32::from_gray(90)))).on_hover_text(format!("{} x {} table", row+1, col+1)); } }); }
                    ui.separator(); ui.button("Insert table"); ui.add_enabled(false, egui::Button::new("Edit table"));
                });
                draw_glyph(ui.painter(), table_menu.response.rect.shrink(5.0), Glyph::Table, Color32::from_rgb(225,225,225));
                icon_button(ui, Glyph::Down, 18.0, "Table options");
                icon_button(ui, Glyph::Clear, 28.0, "Clear formatting (Ctrl+Space)");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icon_button(ui, Glyph::Gear, 30.0, "Settings").clicked() { self.show_about = true; }
                    icon_button(ui, Glyph::Person, 30.0, "Account");
                    icon_button(ui, Glyph::Megaphone, 30.0, "Announcements");
                    icon_button(ui, Glyph::Sparkle, 28.0, "Writing tools");
                    icon_button(ui, Glyph::Down, 18.0, "Writing tools menu");
                });
            });
        });
        if self.show_status_bar {
            egui::TopBottomPanel::bottom("status").exact_height(28.0).frame(egui::Frame::none().fill(BAR)).show(ctx, |ui| {
                let chars = self.docs[self.active].text.chars().count();
                ui.horizontal_centered(|ui| {
                    ui.label(RichText::new(format!("Ln {}, Col {}", self.caret_line, self.caret_col)).color(FG)); ui.separator();
                    ui.label(RichText::new(format!("{chars} characters")).color(FG)); ui.separator();
                    let (aa_rect, _) = ui.allocate_exact_size(Vec2::new(24.0, 18.0), Sense::hover());
                    ui.painter().text(Pos2::new(aa_rect.left()+1.0, aa_rect.center().y), egui::Align2::LEFT_CENTER, "A", FontId::proportional(13.0), Color32::WHITE);
                    ui.painter().text(Pos2::new(aa_rect.left()+10.0, aa_rect.center().y+1.0), egui::Align2::LEFT_CENTER, "A", FontId::proportional(11.0), Color32::WHITE);
                    ui.label(RichText::new("Formatted").color(Color32::WHITE));
                    if !self.status.is_empty() { ui.separator(); ui.label(RichText::new(&self.status).color(FG)); }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new("UTF-8").color(FG));
                        ui.add_space(16.0);
                        ui.label(RichText::new("Windows (CRLF)").color(FG));
                        ui.add_space(16.0);
                        ui.label(RichText::new(format!("{}%", (self.zoom*100.0) as u32)).color(FG));
                        ui.separator();
                    });
                });
            });
        }
        egui::CentralPanel::default().frame(egui::Frame::none().fill(BG).inner_margin(egui::Margin { left: 15.0, right: 15.0, top: 7.0, bottom: 5.0 })).show(ctx, |ui| {
            let doc = &mut self.docs[self.active];
            let font_size = 16.0 * self.zoom;
            let rows = (ui.available_height() / font_size).max(1.0) as usize;
            let editor = TextEdit::multiline(&mut doc.text).id(egui::Id::new("editor")).font(FontId::monospace(font_size)).desired_rows(rows).desired_width(if self.word_wrap { f32::INFINITY } else { 12000.0 }).frame(false).text_color(FG).hint_text("").show(ui);
            if editor.response.changed() { ctx.request_repaint(); }
            if let Some(cursor) = editor.cursor_range {
                let index = cursor.primary.ccursor.index.min(doc.text.chars().count());
                let prefix = doc.text.chars().take(index).collect::<String>();
                self.caret_line = prefix.chars().filter(|c| *c == '\n').count() + 1;
                self.caret_col = prefix.rsplit('\n').next().unwrap_or("").chars().count() + 1;
            }
        });
        if self.show_link {
            egui::Window::new("Link").collapsible(false).resizable(false).default_width(390.0).anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
                ui.add_space(8.0);
                ui.label("Display text");
                let display = ui.add(TextEdit::singleline(&mut self.link_display).id(egui::Id::new("link-display")).hint_text("Text for the link (optional)").frame(false).desired_width(f32::INFINITY));
                if display.has_focus() { ui.painter().line_segment([display.rect.left_bottom(), display.rect.right_bottom()], egui::Stroke::new(2.0_f32, Color32::from_rgb(168, 85, 247))); }
                ui.add_space(12.0);
                ui.label("Address");
                let address = ui.add(TextEdit::singleline(&mut self.link_address).hint_text("Link to an existing webpage").frame(false).desired_width(f32::INFINITY));
                if address.has_focus() { ui.painter().line_segment([address.rect.left_bottom(), address.rect.right_bottom()], egui::Stroke::new(2.0_f32, Color32::from_rgb(168, 85, 247))); }
                ui.add_space(18.0);
                ui.horizontal(|ui| {
                    if ui.add_enabled(!self.link_address.trim().is_empty(), egui::Button::new("Insert")).clicked() {
                        self.show_link = false;
                        self.status = "Link insertion is a visual-only shell in Phase 1".into();
                    }
                    if ui.button("Cancel").clicked() { self.show_link = false; }
                });
            });
        }
        if self.show_about { egui::Window::new("Custom Notepad").collapsible(false).resizable(false).show(ctx, |ui| { ui.label("A Rust desktop notepad inspired by the reference layout."); ui.label(&self.status); if ui.button("Close").clicked() { self.show_about = false; } }); }
    }
}
fn configure_fonts(ctx: &egui::Context) {
    #[cfg(target_os = "windows")]
    {
        let mut fonts = egui::FontDefinitions::default();
        let mut changed = false;
        if let Ok(data) = fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
            fonts.font_data.insert("segoe-ui".into(), egui::FontData::from_owned(data));
            fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "segoe-ui".into());
            changed = true;
        }
        if let Ok(data) = fs::read(r"C:\Windows\Fonts\consola.ttf") {
            fonts.font_data.insert("consolas".into(), egui::FontData::from_owned(data));
            fonts.families.entry(egui::FontFamily::Monospace).or_default().insert(0, "consolas".into());
            changed = true;
        }
        if changed { ctx.set_fonts(fonts); }
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size(Vec2::new(1280.0, 720.0)).with_min_inner_size(Vec2::new(640.0, 420.0)).with_title("Custom Notepad").with_decorations(false).with_resizable(true), ..Default::default() };
    let args = std::env::args().collect::<Vec<_>>();
    let seed_tabs = !args.iter().any(|arg| arg == "--no-seed-tabs");
    eframe::run_native("Custom Notepad", options, Box::new(move |cc| {
        configure_fonts(&cc.egui_ctx);
        let mut app = Notepad::default();
        if seed_tabs {
            app.docs.clear();
            for title in ["-datab", ".NET tr", "AI Skil", "promp", "Most c", "google", "need t", "the FR", "FDR fo", "DEC-0'", "check", "1 know", "after e", "Your c"] {
                app.docs.push(Document { title: title.into(), text: title.into(), path: None, saved_text: String::new() });
            }
            app.docs.push(Document::new());
            app.active = app.docs.len() - 1;
        }
        Ok(Box::new(app))
    }))
}
