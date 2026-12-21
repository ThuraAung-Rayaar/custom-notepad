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
    show_link: bool,
    link_display: String,
    link_address: String,
    show_status_bar: bool,
    word_wrap: bool,
    tab_scroll: f32,
}
impl Default for Notepad {
    fn default() -> Self { Self { docs: vec![Document::new()], active: 0, zoom: 1.0, status: String::new(), show_about: false, show_link: false, link_display: String::new(), link_address: String::new(), show_status_bar: true, word_wrap: true, tab_scroll: 0.0 } }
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
                ui.label(RichText::new("▤").color(Color32::from_rgb(90, 190, 220)).size(16.0));
                if ui.small_button("◄").on_hover_text("Scroll tabs left").clicked() { self.tab_scroll = (self.tab_scroll - 180.0).max(0.0); }
                let strip_width = (ui.available_width() - 92.0).max(80.0);
                egui::ScrollArea::horizontal().id_salt("tab-strip").max_width(strip_width).max_height(32.0).horizontal_scroll_offset(self.tab_scroll).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        for idx in 0..self.docs.len() {
                            let doc = &self.docs[idx];
                            let title = if doc.path.is_none() && !doc.text.trim().is_empty() {
                                doc.text.lines().next().unwrap_or("Untitled").chars().take(6).collect::<String>()
                            } else { doc.title.chars().take(6).collect::<String>() };
                            let label = format!("{} {}", title, if idx == self.active { "×" } else if doc.dirty() { "•" } else { "" });
                            let mut tab = egui::Button::new(RichText::new(label).size(12.5)).stroke(egui::Stroke::NONE);
                            if idx == self.active { tab = tab.fill(Color32::from_rgb(45, 48, 50)); }
                            let response = ui.add(tab);
                            if response.clicked() { self.active = idx; }
                            if response.middle_clicked() && self.docs.len() > 1 {
                                if self.docs[idx].dirty() { self.status = "Tab has unsaved changes; save it before closing".into(); }
                                else { self.docs.remove(idx); self.active = self.active.min(self.docs.len()-1); }
                                break;
                            }
                        }
                    });
                });
                if ui.small_button("►").on_hover_text("Scroll tabs right").clicked() { self.tab_scroll += 180.0; }
                if ui.button("＋").on_hover_text("New tab").clicked() { self.new_tab(); }
            });
        });
        egui::TopBottomPanel::top("ribbon").exact_height(40.0).frame(egui::Frame::none().fill(Color32::from_rgb(43,43,43))).show(ctx, |ui| {
            let has_text = !self.docs[self.active].text.is_empty();
            ui.horizontal_centered(|ui| {
                ui.menu_button("File", |ui| {
                    if ui.button("New tab                                      Ctrl+N").clicked() { self.new_tab(); ui.close_menu(); }
                    ui.add_enabled(false, egui::Button::new("New window                           Ctrl+Shift+N"));
                    ui.add_enabled(false, egui::Button::new("New Markdown tab"));
                    if ui.button("Open                                          Ctrl+O").clicked() { self.open(); ui.close_menu(); }
                    ui.menu_button("Recent                                      ›", |ui| { ui.label("No recent files"); ui.separator(); ui.button("Clear list"); });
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
                    ui.menu_button("Zoom                                      ›", |ui| {
                        if ui.button("Zoom in                                      Ctrl++").clicked() { self.zoom = (self.zoom + 0.1).min(2.0); }
                        if ui.button("Zoom out                                  Ctrl+-").clicked() { self.zoom = (self.zoom - 0.1).max(0.6); }
                        if ui.button("Restore default zoom                   Ctrl+0").clicked() { self.zoom = 1.0; }
                    });
                    if ui.selectable_label(self.show_status_bar, "✓  Status bar").clicked() { self.show_status_bar = !self.show_status_bar; }
                    if ui.selectable_label(self.word_wrap, "✓  Word wrap").clicked() { self.word_wrap = !self.word_wrap; }
                    ui.menu_button("Markdown                                ›", |ui| { ui.label("Markdown options are not specified in this phase."); });
                });
                ui.separator();
                ui.add_space((ui.available_width() * 0.22).max(52.0));
                ui.menu_button("H1 ⌄", |ui| {
                    for item in ["Title", "Subtitle", "Heading", "Subheading", "Section", "Subsection", "Body"] {
                        if ui.selectable_label(item == "Body", item).clicked() { ui.close_menu(); }
                    }
                });
                ui.menu_button("☷ ⌄", |ui| {
                    ui.button("Bulleted list"); ui.button("Numbered list");
                    ui.separator(); ui.add_enabled(false, egui::Button::new("Increase indent")); ui.add_enabled(false, egui::Button::new("Decrease indent"));
                });
                ui.separator();
                ui.button(RichText::new("B").strong()).on_hover_text("Bold");
                ui.button(RichText::new("I").italics()).on_hover_text("Italic");
                ui.button("S̶").on_hover_text("Strikethrough");
                if ui.button("↗").on_hover_text("Link").clicked() { self.show_link = true; self.link_display.clear(); self.link_address.clear(); }
                ui.menu_button("▦ ⌄", |ui| {
                    ui.label("Insert table");
                    for row in 0..5 { ui.horizontal(|ui| { for col in 0..5 { ui.add_sized(Vec2::splat(22.0), egui::Button::new(" ").stroke(egui::Stroke::new(1.0, Color32::from_gray(90)))).on_hover_text(format!("{} × {} table", row+1, col+1)); } }); }
                    ui.separator(); ui.button("Insert table"); ui.add_enabled(false, egui::Button::new("Edit table                         ›"));
                });
                ui.button("A̸b").on_hover_text("Clear formatting (Ctrl+Space)");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("⚙").on_hover_text("Settings").clicked() { self.show_about = true; }
                    ui.button("◎").on_hover_text("Account"); ui.button("♧").on_hover_text("Announcements"); ui.button("✦⌄").on_hover_text("Writing tools");
                });
            });
        });
        if self.show_status_bar {
            egui::TopBottomPanel::bottom("status").exact_height(28.0).frame(egui::Frame::none().fill(BAR)).show(ctx, |ui| {
                let chars = self.docs[self.active].text.chars().count();
                ui.horizontal_centered(|ui| {
                    ui.label(RichText::new("Ln 1, Col 1").color(FG)); ui.separator();
                    ui.label(RichText::new(format!("{chars} characters")).color(FG)); ui.separator();
                    ui.label(RichText::new("Ⓐ Formatted").color(Color32::WHITE));
                    if !self.status.is_empty() { ui.separator(); ui.label(RichText::new(&self.status).color(FG)); }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new("UTF-8").color(FG)); ui.separator();
                        ui.label(RichText::new("Windows (CRLF)").color(FG)); ui.separator();
                        ui.label(RichText::new(format!("{}%", (self.zoom*100.0) as u32)).color(FG));
                    });
                });
            });
        }
        egui::CentralPanel::default().frame(egui::Frame::none().fill(BG).inner_margin(egui::Margin { left: 15.0, right: 15.0, top: 7.0, bottom: 5.0 })).show(ctx, |ui| {
            let doc = &mut self.docs[self.active];
            let font = FontId::monospace(16.0 * self.zoom);
            let out = ui.add_sized(ui.available_size(), TextEdit::multiline(&mut doc.text).id(egui::Id::new("editor")).font(font).desired_width(f32::INFINITY).frame(false).text_color(FG).hint_text(""));
            if out.changed() { ctx.request_repaint(); }
        });
        if self.show_link {
            egui::Window::new("Link").collapsible(false).resizable(false).default_width(390.0).anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
                ui.add_space(8.0);
                ui.label("Display text");
                let display = ui.add(TextEdit::singleline(&mut self.link_display).hint_text("Text for the link (optional)").frame(false).desired_width(f32::INFINITY));
                if display.has_focus() { ui.painter().line_segment([display.rect.left_bottom(), display.rect.right_bottom()], egui::Stroke::new(2.0, Color32::from_rgb(168, 85, 247))); }
                ui.add_space(12.0);
                ui.label("Address");
                let address = ui.add(TextEdit::singleline(&mut self.link_address).hint_text("Link to an existing webpage").frame(false).desired_width(f32::INFINITY));
                if address.has_focus() { ui.painter().line_segment([address.rect.left_bottom(), address.rect.right_bottom()], egui::Stroke::new(2.0, Color32::from_rgb(168, 85, 247))); }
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
fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size(Vec2::new(1280.0, 720.0)).with_min_inner_size(Vec2::new(640.0, 420.0)).with_title("Custom Notepad"), ..Default::default() };
    let seed_tabs = std::env::args().any(|arg| arg == "--seed-tabs");
    eframe::run_native("Custom Notepad", options, Box::new(move |_| {
        let mut app = Notepad::default();
        if seed_tabs {
            for title in ["-datab", ".NET tr", "AI Skil", "promp", "Most c", "google", "need t", "the FR", "FDR fo", "DEC-0'", "check", "1 know", "after e", "Your c"] {
                app.docs.push(Document { title: title.into(), text: title.into(), path: None, saved_text: String::new() });
            }
            app.docs.push(Document::new());
            app.active = app.docs.len() - 1;
        }
        Ok(Box::new(app))
    }))
}
