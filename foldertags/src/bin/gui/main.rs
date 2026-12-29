#![windows_subsystem = "windows"] // no console window

mod player;

use eframe::egui::{self, Color32, Key, Modifiers, RichText, TextEdit};
use foldertags::sidecar::{FILENAME, FolderTags};
use foldertags::{Album, Summary, read_album, search};
use player::Player;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

const MISSING: Color32 = Color32::from_rgb(220, 80, 70);
const MIXED: Color32 = Color32::from_rgb(200, 135, 30);

/// name, tag, and its position in ALBUM_FIELDS
const ALBUM: &[(&str, &str, Option<usize>)] = &[
    ("Genre", "GENRE", Some(3)),
    ("Keywords", "KEYWORDS", None),
    ("Year", "YEAR", Some(2)),
    ("Album artist", "ALBUMARTIST", Some(0)),
    ("Album", "ALBUM", Some(1)),
];
/// name, tag, width
const TRACK: &[(&str, &str, f32)] =
    &[("#", "TRACKNUMBER", 36.0), ("Artist", "ARTIST", 200.0), ("Title", "TITLE", 280.0), ("Genre", "GENRE", 170.0)];

/// what is typed in one input field
#[derive(Default)]
struct Cell {
    text: String,
    /// leave the value empty, although the files have one
    empty: bool,
}

struct Editor {
    album: Album,
    tags: FolderTags,
    /// folder.tags can't be read: nothing can be edited, so nothing gets lost
    error: Option<String>,
    fields: Vec<Cell>,
    tracks: Vec<Vec<Cell>>,
    focus: bool,
    /// search text, and what was suggested: it follows the suggestion until it is edited
    query: String,
    suggested: String,
}

impl Editor {
    fn new(album: Album) -> Self {
        let (tags, error) = match FolderTags::load(&album.dir) {
            Ok(t) => (t, None),
            Err(e) => (FolderTags::default(), Some(e)),
        };
        let cell = |track: Option<&str>, key: &str| match tags.get(track, key) {
            Some(v) => Cell { empty: v.is_empty(), text: v.join("; ") },
            None => Cell::default(),
        };
        let fields = ALBUM.iter().map(|f| cell(None, f.1)).collect();
        let tracks = album.tracks.iter().map(|t| TRACK.iter().map(|f| cell(Some(&t.path), f.1)).collect()).collect();
        Self { album, tags, error, fields, tracks, focus: true, query: String::new(), suggested: String::new() }
    }
}

/// what to do once the question about unsaved changes is answered
enum Next {
    Open(PathBuf),
    Close,
}

#[derive(Default)]
struct App {
    editor: Option<Editor>,
    loading: Option<Receiver<Result<Album, String>>>,
    asking: Option<Next>,
    closing: bool,
    note: String,
    player: Player,
    /// where the seek bar is held
    seeking: Option<f32>,
}

impl App {
    /// Reads in the background, so the window stays responsive on a slow network.
    fn open(&mut self, path: PathBuf, ctx: &egui::Context) {
        // a dropped file stands for its folder
        let dir = if path.is_file() { path.parent().map(PathBuf::from).unwrap_or(path) } else { path };
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        self.note = format!("Reading {} ...", dir.display());
        self.loading = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(read_album(&dir).map_err(|e| format!("{}: {e}", dir.display())));
            ctx.request_repaint();
        });
    }

    fn changed(&self) -> bool {
        self.editor.as_ref().is_some_and(|e| e.tags.changed())
    }

    fn save(&mut self) -> bool {
        let Some(e) = &mut self.editor else { return true };
        let r = e.tags.save();
        self.note = match &r {
            Ok(()) if e.tags.exists() => format!("Saved to {FILENAME}"),
            Ok(()) => format!("Nothing left to correct, {FILENAME} removed"),
            Err(e) => e.clone(),
        };
        r.is_ok()
    }

    fn go(&mut self, next: Next, ctx: &egui::Context) {
        match next {
            Next::Open(p) => self.open(p, ctx),
            Next::Close => {
                self.closing = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    fn draw(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if let Some(path) = ctx.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf())) {
            if self.changed() { self.asking = Some(Next::Open(path)) } else { self.open(path, &ctx) }
        }
        if ctx.input(|i| i.viewport().close_requested()) && self.changed() && !self.closing {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.asking = Some(Next::Close);
        }
        if let Some(r) = self.loading.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.loading = None;
            self.note.clear();
            match r {
                Ok(a) => {
                    self.player.stop();
                    self.editor = Some(Editor::new(a));
                }
                Err(e) => self.note = e,
            }
        }
        if self.asking.is_none() && self.changed() && ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::S)) {
            self.save();
        }
        self.ask(&ctx);

        if let Some(e) = self.player.update() {
            self.note = e;
        }
        let changed = self.changed();
        egui::Panel::bottom("bar").show(ui, |ui| {
            ui.add_space(6.0);
            self.draw_player(ui);
            ui.horizontal(|ui| {
                let save = egui::Button::new(RichText::new("   Save   ").size(16.0));
                if ui.add_enabled(changed, save).on_hover_text("Ctrl+S").clicked() {
                    self.save();
                }
                if ui.add_enabled(changed, egui::Button::new("Undo all")).clicked() {
                    if let Some(e) = self.editor.take() {
                        self.editor = Some(Editor::new(e.album));
                    }
                }
                if changed {
                    ui.label("Not saved yet");
                }
                ui.label(&self.note);
            });
            ui.add_space(4.0);
        });
        egui::CentralPanel::default().show(ui, |ui| match &mut self.editor {
            Some(e) => e.draw(ui, &mut self.player),
            None => _ = ui.centered_and_justified(|ui| ui.label(RichText::new("Drop an album folder here").size(22.0).weak())),
        });
    }

    fn draw_player(&mut self, ui: &mut egui::Ui) {
        let Some(path) = self.player.path() else { return };
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        ui.horizontal(|ui| {
            if icon(ui, if self.player.paused() { Icon::Play } else { Icon::Pause }) {
                self.player.toggle();
            }
            if icon(ui, Icon::Stop) {
                return self.player.stop();
            }
            if let Some(len) = self.player.len() {
                let mut pos = self.seeking.unwrap_or(self.player.pos().as_secs_f32()).min(len.as_secs_f32());
                ui.spacing_mut().slider_width = 420.0;
                let r = ui.add(egui::Slider::new(&mut pos, 0.0..=len.as_secs_f32()).show_value(false));
                // jump when the mouse is let go, not all the way along
                self.seeking = (r.is_pointer_button_down_on() || r.dragged()).then_some(pos);
                if r.drag_stopped() || (r.changed() && self.seeking.is_none()) {
                    self.player.seek(Duration::from_secs_f32(pos));
                }
                ui.monospace(format!("{} / {}", time(pos), time(len.as_secs_f32())));
            }
            ui.label(name);
        });
        ui.add_space(4.0);
        if !self.player.paused() {
            ui.ctx().request_repaint_after(Duration::from_millis(200));
        }
    }

    fn ask(&mut self, ctx: &egui::Context) {
        if self.asking.is_none() {
            return;
        }
        egui::Modal::new(egui::Id::unique("unsaved")).show(ctx, |ui| {
            ui.heading("Save your changes first?");
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let save = ui.button("Save").clicked();
                let discard = ui.button("Don't save").clicked();
                if ui.button("Cancel").clicked() || ctx.input(|i| i.key_pressed(Key::Escape)) {
                    self.asking = None;
                } else if save || discard {
                    let next = self.asking.take();
                    if discard || self.save() {
                        self.editor = if discard { None } else { self.editor.take() };
                        self.go(next.unwrap(), ctx);
                    }
                }
            });
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        self.draw(ui);
    }
}

/// Text that can be selected with the mouse, or copied as a whole with a right click.
fn copyable(ui: &mut egui::Ui, text: RichText, plain: &str) -> egui::Response {
    let r = ui.add(egui::Label::new(text).selectable(true).sense(egui::Sense::click()));
    r.context_menu(|ui| copy_button(ui, plain));
    r
}

fn text_menu(r: &egui::Response, text: &str) {
    r.context_menu(|ui| {
        copy_button(ui, text);
        if ui.button("Paste").clicked() {
            r.request_focus();
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::RequestPaste);
            ui.close();
        }
    });
}

fn copy_button(ui: &mut egui::Ui, text: &str) {
    if ui.add_enabled(!text.is_empty(), egui::Button::new("Copy")).clicked() {
        ui.ctx().copy_text(text.into());
        ui.close();
    }
}

#[derive(Clone, Copy)]
enum Icon {
    Play,
    Pause,
    Stop,
}

/// A button with a drawn sign: fonts have these only as emoji, or not at all. True if clicked.
fn icon(ui: &mut egui::Ui, icon: Icon) -> bool {
    let r = ui.add_sized([32.0, 22.0], egui::Button::new(""));
    let color = ui.style().interact(&r).text_color();
    let c = r.rect.center();
    let bar = |x0: f32, x1: f32| egui::Rect::from_min_max(c + egui::vec2(x0, -5.0), c + egui::vec2(x1, 5.0));
    let p = ui.painter();
    match icon {
        Icon::Play => _ = p.add(egui::Shape::convex_polygon(
            vec![c + egui::vec2(-4.0, -5.5), c + egui::vec2(5.5, 0.0), c + egui::vec2(-4.0, 5.5)], color, egui::Stroke::NONE)),
        Icon::Pause => {
            p.rect_filled(bar(-4.5, -1.5), 0.0, color);
            p.rect_filled(bar(1.5, 4.5), 0.0, color);
        }
        Icon::Stop => _ = p.rect_filled(bar(-5.0, 5.0), 0.0, color),
    }
    r.clicked()
}

fn time(s: f32) -> String {
    format!("{}:{:02}", s as u32 / 60, s as u32 % 60)
}

/// typed text -> value; None: use the files' own
fn value(key: &str, c: &Cell) -> Option<Vec<String>> {
    if c.empty {
        return Some(Vec::new());
    }
    let parts: Vec<String> = match key {
        "GENRE" => c.text.split(';').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect(),
        _ => Some(c.text.trim().to_string()).filter(|s| !s.is_empty()).into_iter().collect(),
    };
    (!parts.is_empty()).then_some(parts)
}

impl Editor {
    /// Search text: what was corrected here, else the folder's name, else the tags.
    fn suggest(&self) -> String {
        let typed = |key| ALBUM.iter().position(|f| f.1 == key).map(|i| self.fields[i].text.trim().to_string()).filter(|s| !s.is_empty());
        let tag = |i| match self.album.summary(i) {
            Summary::Same(v) => Some(v),
            _ => None,
        };
        let folder = search::from_folder(&self.album.dir);
        let artist = typed("ALBUMARTIST").or(folder.clone().map(|f| f.0)).or(tag(0));
        let album = typed("ALBUM").or(folder.map(|f| f.1)).or(tag(1));
        match (artist, album) {
            (a, Some(b)) => format!("{} {b}", a.unwrap_or_default()).trim().into(),
            _ => search::plain(&self.album.dir),
        }
    }

    fn draw(&mut self, ui: &mut egui::Ui, player: &mut Player) {
        let new = self.suggest();
        if new != self.suggested {
            if self.query == self.suggested {
                self.query = new.clone();
            }
            self.suggested = new;
        }
        ui.horizontal(|ui| {
            let r = ui.add(TextEdit::singleline(&mut self.query).id(egui::Id::unique("query")).desired_width(420.0));
            text_menu(&r, &self.query);
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            let r = ui.button("Search Discogs").on_hover_text("Opens your browser. Edit the text first if needed.");
            if (r.clicked() || enter) && !self.query.trim().is_empty() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(search::discogs(&self.query)));
            }
        });
        ui.add_space(4.0);
        let Self { album, tags, fields, tracks, .. } = self;
        let name = album.dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        copyable(ui, RichText::new(&name).heading(), &name);
        let path = album.dir.display().to_string();
        copyable(ui, RichText::new(&path).weak(), &path);
        let own = album.dir.join(FILENAME);
        for s in album.sidecars.iter().filter(|s| **s != own) {
            ui.colored_label(MIXED, format!("Also applies here: {}", s.display()));
        }
        if let Some(e) = &self.error {
            ui.add_space(8.0);
            ui.colored_label(MISSING, e);
            ui.label("Fix or delete the file, then drop the folder again.");
            ui.disable();
        }
        ui.add_space(8.0);
        egui::Grid::new("album").num_columns(3).spacing([12.0, 8.0]).show(ui, |ui| {
            for ((name, key, pos), c) in ALBUM.iter().zip(fields.iter_mut()) {
                ui.label(*name);
                let missing = if *key == "GENRE" { "missing    (several: Jazz; Funk)" } else { "missing" };
                let (hint, present) = match pos.map(|p| album.summary(p)) {
                    None => (("separate with commas: psychedelic, late night".into(), None), false),
                    Some(Summary::Missing) => ((missing.into(), Some(MISSING)), false),
                    Some(Summary::Same(v)) => ((v, None), true),
                    Some(Summary::Mixed(v)) => ((format!("{} different: {}", v.len(), v.join(" | ")), Some(MIXED)), true),
                };
                let id = egui::Id::unique(("album", *key));
                input(ui, id, 520.0, tags, None, key, c, hint);
                if std::mem::take(&mut self.focus) {
                    ui.memory_mut(|m| m.request_focus(id));
                }
                if present || c.empty {
                    let r = ui.checkbox(&mut c.empty, "leave empty");
                    if r.on_hover_text("The value in the files is wrong, and you don't know the right one").changed() {
                        c.text.clear();
                        tags.set(None, key, value(key, c));
                    }
                }
                ui.end_row();
            }
        });
        ui.label(RichText::new("Grey is what the files say. Type to correct it, delete your text to go back.").weak());
        ui.add_space(4.0);
        egui::CollapsingHeader::new(format!("Show {FILENAME}")).show(ui, |ui| {
            let t = tags.text();
            ui.monospace(if t.is_empty() { "(no file needed)" } else { &t });
        });
        ui.separator();
        // the album's genre as typed above goes for all tracks without their own
        let genre = fields[0].text.trim().to_string();
        egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
            egui::Grid::new("tracks").num_columns(6).striped(true).spacing([8.0, 4.0]).show(ui, |ui| {
                ui.label("");
                for (name, ..) in TRACK {
                    ui.strong(*name);
                }
                ui.strong("File");
                ui.end_row();
                for (t, cells) in album.tracks.iter().zip(tracks.iter_mut()) {
                    let path = album.dir.join(&t.path);
                    let current = player.path() == Some(&path);
                    if icon(ui, if current && !player.paused() { Icon::Pause } else { Icon::Play }) {
                        let ctx = ui.ctx().clone();
                        if current { player.toggle() } else { player.play(path, move || ctx.request_repaint()) }
                    }
                    let own = t.album[3].join("; ");
                    let g = if fields[0].empty { "left empty" } else if genre.is_empty() { &own } else { &genre };
                    for (((_, key, width), c), v) in TRACK.iter().zip(cells.iter_mut()).zip([&t.number, &t.artist, &t.title, g]) {
                        let hint = match v {
                            "" if t.error.is_some() => ("can't be read".into(), Some(MIXED)),
                            "" => (if *width < 50.0 { "-" } else { "missing" }.into(), Some(MISSING)),
                            v => (v.to_string(), None),
                        };
                        input(ui, egui::Id::unique((&t.path, *key)), *width, tags, Some(&t.path), key, c, hint);
                    }
                    let file = copyable(ui, RichText::new(&t.path).weak(), &t.path);
                    if let Some(e) = &t.error {
                        file.on_hover_text(e);
                    }
                    ui.end_row();
                }
            });
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn input(ui: &mut egui::Ui, id: egui::Id, width: f32, tags: &mut FolderTags, track: Option<&str>, key: &str, c: &mut Cell, (hint, mark): (String, Option<Color32>)) {
    // only real values, not "missing" or an explanation
    let grey = if c.empty || mark.is_some() || key == "KEYWORDS" { String::new() } else { hint.clone() };
    let hint = if c.empty { "left empty".into() } else { hint };
    let mark = mark.filter(|_| c.text.is_empty() && !c.empty);
    let mut edit = TextEdit::singleline(&mut c.text).id(id).desired_width(width).hint_text(hint);
    if let Some(color) = mark {
        edit = edit.background_color(color.gamma_multiply(0.25));
    }
    let r = ui.add_sized([width, 22.0], edit);
    // the grey text can't be selected: an empty field copies it as a whole
    let shown = if c.text.is_empty() { grey.as_str() } else { c.text.as_str() };
    text_menu(&r, shown);
    if c.text.is_empty() && !shown.is_empty() && r.has_focus() && ui.input(|i| i.events.contains(&egui::Event::Copy)) {
        ui.ctx().copy_text(shown.into());
    }
    if r.changed() {
        c.empty = false;
        tags.set(track, key, value(key, c));
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1100.0, 720.0]).with_drag_and_drop(true),
        ..Default::default()
    };
    eframe::run_native("foldertags", options, Box::new(|cc| {
        // input fields need to look like some
        cc.egui_ctx.all_styles_mut(|s| {
            let line = s.visuals.weak_text_color().gamma_multiply(0.6);
            s.visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, line);
        });
        let mut app = App::default();
        if let Some(p) = std::env::args_os().nth(1) {
            app.open(p.into(), &cc.egui_ctx);
        }
        Ok(Box::new(app))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, RawInput};
    use std::fs;

    /// the real window code without a window, on a made-up album in the temp folder
    struct Ui(App, egui::Context, PathBuf, Vec<egui::OutputCommand>);

    impl Ui {
        fn new(name: &str, sidecar: Option<&str>) -> Self {
            let dir = std::env::temp_dir().join(format!("foldertags-test-{}-{name}", std::process::id()));
            _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(dir.join("CD2")).unwrap();
            fs::write(dir.join("01 a.mp3"), b"").unwrap();
            fs::write(dir.join("CD2/02 b.mp3"), b"").unwrap();
            if let Some(s) = sidecar {
                fs::write(dir.join(FILENAME), s).unwrap();
            }
            let editor = Editor::new(read_album(&dir).unwrap());
            let mut u = Self(App { editor: Some(editor), ..Default::default() }, Default::default(), dir, vec![]);
            u.frame(vec![]);
            u.frame(vec![]);
            u
        }
        fn frame(&mut self, events: Vec<Event>) {
            let screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1100.0, 720.0)));
            let mut out = self.1.run_ui(RawInput { events, screen_rect, ..Default::default() }, |ui| self.0.draw(ui));
            out.textures_delta.clear(); // nothing is drawn here
            self.3.append(&mut out.platform_output.commands);
        }
        fn type_in(&mut self, id: egui::Id, text: &str) {
            self.1.memory_mut(|m| m.request_focus(id));
            self.frame(vec![]);
            self.frame(vec![Event::Text(text.into())]);
        }
        fn ctrl(&mut self, key: Key) {
            self.frame(vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND }]);
        }
        fn file(&self) -> Option<String> {
            fs::read_to_string(self.2.join(FILENAME)).ok()
        }
    }

    impl Drop for Ui {
        fn drop(&mut self) {
            _ = fs::remove_dir_all(&self.2);
        }
    }

    fn album(key: &str) -> egui::Id {
        egui::Id::unique(("album", key))
    }

    #[test]
    fn type_and_save() {
        let mut u = Ui::new("type", None);
        u.frame(vec![Event::Text("Jazz; Funk".into())]); // the cursor is in Genre from the start
        u.type_in(album("KEYWORDS"), "psychedelic, Hammond, late night");
        u.type_in(egui::Id::unique((&"CD2/02 b.mp3".to_string(), "TITLE")), "Say \"Encore\"");
        assert_eq!(u.file(), None, "nothing is written before saving");
        u.ctrl(Key::S);
        assert_eq!(u.file().unwrap(), concat!("[\n  { \"GENRE\": [\"Jazz\", \"Funk\"], \"KEYWORDS\": \"psychedelic, Hammond, late night\" },\n",
            "  { \"@\": \"CD2/02 b.mp3\", \"TITLE\": \"Say \\\"Encore\\\"\" }\n]\n"));
        assert!(!u.0.changed());
        assert_eq!(fs::read_dir(&u.2).unwrap().count(), 3, "no temporary file left");
    }

    #[test]
    fn existing_file_is_shown_and_can_be_emptied() {
        let mut u = Ui::new("existing", Some(r#"[{"genre": "Jazz", "KEYWORDS": "moog, dub"}]"#));
        let e = u.0.editor.as_ref().unwrap();
        assert_eq!((e.fields[0].text.as_str(), e.fields[1].text.as_str()), ("Jazz", "moog, dub"));
        assert!(!u.0.changed());
        for key in ["GENRE", "KEYWORDS"] {
            u.type_in(album(key), "");
            u.ctrl(Key::A);
            u.frame(vec![Event::Key { key: Key::Delete, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
        }
        u.ctrl(Key::S);
        assert_eq!(u.file(), None, "no corrections, no file");
    }

    #[test]
    fn broken_file_is_left_alone() {
        let mut u = Ui::new("broken", Some("[{\"GENRE\": \"Jazz\",}]"));
        assert!(u.0.editor.as_ref().unwrap().error.is_some());
        u.type_in(album("GENRE"), "Rock");
        u.ctrl(Key::S);
        assert_eq!(u.file().unwrap(), "[{\"GENRE\": \"Jazz\",}]");
    }

    #[test]
    fn unsaved_changes_are_not_lost_when_closing() {
        let mut u = Ui::new("close", None);
        u.frame(vec![Event::Text("Rock".into())]);
        let mut input = RawInput::default();
        input.viewports.entry(egui::ViewportId::ROOT).or_default().events.push(egui::ViewportEvent::Close);
        u.1.run_ui(input, |ui| u.0.draw(ui)).textures_delta.clear();
        assert!(matches!(u.0.asking, Some(Next::Close)));
    }

    #[test]
    fn search_and_copy() {
        let mut u = Ui::new("search", None);
        let e = u.0.editor.as_mut().unwrap();
        e.album.dir = "X/Some Artist -1971- Some Album [FLAC]".into();
        for t in &mut e.album.tracks {
            t.error = None;
            t.album[2] = vec!["1971".into()];
        }
        u.frame(vec![]);
        assert_eq!(u.0.editor.as_ref().unwrap().query, "Some Artist Some Album");
        u.type_in(album("ALBUM"), "Better Name");
        u.frame(vec![]);
        assert_eq!(u.0.editor.as_ref().unwrap().query, "Some Artist Better Name");
        u.1.memory_mut(|m| m.request_focus(egui::Id::unique("query")));
        u.frame(vec![]);
        u.frame(vec![Event::Key { key: Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
        assert!(matches!(&u.3[..], [egui::OutputCommand::OpenUrl(o)] if o.url.ends_with("?q=Some+Artist+Better+Name&type=all")), "{:?}", u.3);
        u.3.clear();
        // grey value of an empty field, and typed text
        u.1.memory_mut(|m| m.request_focus(album("YEAR")));
        u.frame(vec![]);
        u.frame(vec![Event::Copy]);
        u.type_in(album("GENRE"), "Rock");
        u.ctrl(Key::A);
        u.frame(vec![Event::Copy]);
        let copied: Vec<_> = u.3.iter().filter_map(|c| if let egui::OutputCommand::CopyText(t) = c { Some(t.as_str()) } else { None }).collect();
        assert_eq!(copied, ["1971", "Rock"]);
    }

    /// Needs a sound device; the made-up file is silent.
    #[test]
    #[ignore]
    fn player_buttons() {
        let mut u = Ui::new("player", None);
        let mut f = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x80\x3e\0\0\x02\0\x10\0data".to_vec();
        f.extend(960_000u32.to_le_bytes()); // one minute
        f.resize(44 + 960_000, 0);
        f[4..8].copy_from_slice(&960_036u32.to_le_bytes());
        fs::write(u.2.join("01 a.mp3"), f).unwrap();
        let row = 298.0 + 30.0; // first track
        let click = |u: &mut Ui, x: f32, y: f32| {
            let pos = egui::pos2(x, y);
            let button = |pressed| Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
            u.frame(vec![Event::PointerMoved(pos)]);
            u.frame(vec![button(true)]);
            u.frame(vec![button(false)]);
            for _ in 0..50 {
                std::thread::sleep(Duration::from_millis(10));
                u.frame(vec![]);
            }
        };
        click(&mut u, 18.0, row); // play in the first row
        assert!(u.0.player.path().is_some_and(|p| p.ends_with("01 a.mp3")), "{}", u.0.note);
        assert_eq!(u.0.player.len().unwrap().as_secs(), 60);
        let bar = 720.0 - 52.0;
        click(&mut u, 300.0, bar); // middle of the seek bar
        let s = u.0.player.pos().as_secs_f32();
        assert!((20.0..45.0).contains(&s), "{s}");
        click(&mut u, 18.0, bar);
        assert!(u.0.player.paused());
        click(&mut u, 18.0, row); // the row's button goes on
        assert!(!u.0.player.paused());
        click(&mut u, 48.0, bar); // stop
        assert!(u.0.player.path().is_none());
    }
}
