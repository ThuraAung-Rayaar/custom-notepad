use eframe::egui::{self, Color32, FontId, Key, RichText, TextEdit, Vec2};
use std::{fs, path::PathBuf};

const BG: Color32 = Color32::from_rgb(39, 39, 39);
const BAR: Color32 = Color32::from_rgb(31, 31, 31);
const FG: Color32 = Color32::from_rgb(210, 210, 210);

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
}
impl Default for Notepad {
    fn default() -> Self { Self { docs: vec![Document::new()], active: 0, zoom: 1.0, status: String::new(), show_about: false } }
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
        visuals.widgets.hovered.bg_fill = Color32::from_rgb(58, 58, 58);
        visuals.widgets.hovered.bg_stroke = egui::Stroke::NONE;
        visuals.widgets.active.bg_fill = Color32::from_rgb(65, 65, 65);
        visuals.widgets.active.bg_stroke = egui::Stroke::NONE;
        ctx.set_visuals(visuals);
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

        egui::TopBottomPanel::top("tabs").exact_height(31.0).frame(egui::Frame::none().fill(BAR)).show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                for idx in 0..self.docs.len() {
                    let doc = &self.docs[idx];
                    let label = format!("{}{}", doc.title, if doc.dirty() { "  •" } else { "  ×" });
                    let mut tab = egui::Button::new(RichText::new(label).size(12.5)).stroke(egui::Stroke::NONE);
                    if idx == self.active { tab = tab.fill(Color32::from_rgb(45, 48, 50)); }
                    let response = ui.add(tab);
                    if response.clicked() { self.active = idx; }
                    if response.middle_clicked() && self.docs.len() > 1 {
                        if self.docs[idx].dirty() {
                            self.status = "Tab has unsaved changes; save it before closing".into();
                        } else {
                            self.docs.remove(idx);
                            self.active = self.active.min(self.docs.len()-1);
                        }
                        break;
                    }
                }
                if ui.button("＋").on_hover_text("New tab (Ctrl+N)").clicked() { self.new_tab(); }
            });
        });
        egui::TopBottomPanel::top("ribbon").exact_height(34.0).frame(egui::Frame::none().fill(Color32::from_rgb(43,43,43))).show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                ui.menu_button("File", |ui| {
                    if ui.button("New tab       Ctrl+N").clicked() { self.new_tab(); ui.close_menu(); }
                    if ui.button("Open…         Ctrl+O").clicked() { self.open(); ui.close_menu(); }
                    if ui.button("Save           Ctrl+S").clicked() { self.save(false); ui.close_menu(); }
                    if ui.button("Save as…").clicked() { self.save(true); ui.close_menu(); }
                    if ui.button("Close tab      Ctrl+W").clicked() { self.close_active(); ui.close_menu(); }
                });
                ui.menu_button("Edit", |ui| {
                    ui.label("Use the standard Ctrl+A, Ctrl+C, Ctrl+X, and Ctrl+V shortcuts in the editor.");
                });
                ui.menu_button("View", |ui| {
                    if ui.button("Zoom in       Ctrl+=").clicked() { self.zoom = (self.zoom + 0.1).min(2.0); }
                    if ui.button("Zoom out      Ctrl+-").clicked() { self.zoom = (self.zoom - 0.1).max(0.6); }
                    if ui.button("Reset zoom    Ctrl+0").clicked() { self.zoom = 1.0; }
                });
                ui.separator();
                ui.add_space((ui.available_width() * 0.30).max(80.0));
                if ui.button("H1⌄").clicked() { self.status = "Plain-text editor: headings are not applied as rich text.".into(); }
                ui.button("☷⌄"); ui.separator();
                for (symbol, tip) in [("B", "Bold"), ("I", "Italic"), ("S̶", "Strikethrough"), ("↗", "Link"), ("▦", "Table"), ("A◌", "Clear formatting")] {
                    ui.add_enabled(false, egui::Button::new(RichText::new(symbol).strong().size(16.0))).on_hover_text(format!("{tip} (formatting toolbar preview)"));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("⚙").on_hover_text("Settings").clicked() { self.show_about = true; }
                    ui.button("☻").on_hover_text("Profile"); ui.button("◁").on_hover_text("Send feedback"); ui.button("✦⌄").on_hover_text("Editor tools");
                });
            });
        });
        egui::TopBottomPanel::bottom("status").exact_height(31.0).frame(egui::Frame::none().fill(BAR)).show(ctx, |ui| {
            let doc = &self.docs[self.active];
            let chars = doc.text.chars().count();
            let line_count = doc.text.lines().count().max(1);
            ui.horizontal_centered(|ui| {
                ui.label(RichText::new(format!("{line_count} lines")).color(FG)); ui.separator();
                ui.label(RichText::new(format!("{chars} characters")).color(FG));
                if !self.status.is_empty() { ui.separator(); ui.label(RichText::new(&self.status).color(FG)); }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new("UTF-8").color(FG)); ui.separator();
                    ui.label(RichText::new("Windows (CRLF)").color(FG)); ui.separator();
                    ui.label(RichText::new(format!("{}%", (self.zoom*100.0) as u32)).color(FG)); ui.separator();
                    ui.label(RichText::new("Plain text").color(FG));
                });
            });
        });
        egui::CentralPanel::default().frame(egui::Frame::none().fill(BG).inner_margin(egui::Margin { left: 15.0, right: 15.0, top: 7.0, bottom: 5.0 })).show(ctx, |ui| {
            let doc = &mut self.docs[self.active];
            let font = FontId::monospace(16.0 * self.zoom);
            let out = ui.add_sized(ui.available_size(), TextEdit::multiline(&mut doc.text).id(egui::Id::new("editor")).font(font).desired_width(f32::INFINITY).frame(false).text_color(FG).hint_text(""));
            if out.changed() { ctx.request_repaint(); }
        });
        if self.show_about { egui::Window::new("Custom Notepad").collapsible(false).resizable(false).show(ctx, |ui| { ui.label("A Rust desktop notepad inspired by the reference layout."); ui.label(&self.status); if ui.button("Close").clicked() { self.show_about = false; } }); }
    }
}
fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size(Vec2::new(1280.0, 720.0)).with_min_inner_size(Vec2::new(640.0, 420.0)).with_title("Custom Notepad"), ..Default::default() };
    eframe::run_native("Custom Notepad", options, Box::new(|_| Ok(Box::<Notepad>::default())))
}
