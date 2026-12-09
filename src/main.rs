#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use egui::{Align2, Color32, CornerRadius, FontFamily, FontId, Margin, RichText, Sense, Stroke};
use papier::i18n::{fill, Lang, Strings};
use papier::pdfops::{self, Done, Fail};
use papier::settings::{Output, Settings, SCALES};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;

// --- Charte « Papier », relevée dans la feuille de style d'ArtCraft (2026-12-09) ---
const BG: Color32 = Color32::from_rgb(0xF2, 0xF1, 0xEE); // --bg
const RAISED: Color32 = Color32::from_rgb(0xFA, 0xF9, 0xF7); // --bg-raised
const SUNKEN: Color32 = Color32::from_rgb(0xE9, 0xE8, 0xE4); // --bg-sunken
const INK: Color32 = Color32::from_rgb(0x10, 0x10, 0x14); // --ink
const MUTED: Color32 = Color32::from_rgba_premultiplied(0x0A, 0x0A, 0x0C, 0x9E); // --muted
const FAINT: Color32 = Color32::from_rgba_premultiplied(0x07, 0x07, 0x08, 0x6B); // --faint
const LINE: Color32 = Color32::from_rgba_premultiplied(0x03, 0x03, 0x03, 0x29); // --line
const LINE_STRONG: Color32 = Color32::from_rgba_premultiplied(0x06, 0x06, 0x08, 0x66); // --line-strong
const ACCENT: Color32 = Color32::from_rgb(0x2D, 0x81, 0xFF); // --accent
const ACCENT_INK: Color32 = Color32::from_rgb(0x16, 0x59, 0xC4); // --accent-ink
const DANGER: Color32 = Color32::from_rgb(0xB3, 0x26, 0x1E); // --danger
const PAPER: Color32 = Color32::from_rgb(0xF2, 0xF1, 0xEE); // --invert-fg

fn medium() -> FontFamily {
    FontFamily::Name(Arc::from("medium"))
}
fn semibold() -> FontFamily {
    FontFamily::Name(Arc::from("semibold"))
}
fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

/// Icône de la fenêtre et de la barre des tâches : carré encre, « P » papier.
/// Le fichier est en BGRA (sortie GDI+) ; egui attend du RGBA.
const ICON_BGRA: &[u8] = include_bytes!("../assets/icon/icon.bgra");

fn app_icon() -> egui::IconData {
    let mut rgba = ICON_BGRA.to_vec();
    for pixel in rgba.chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    egui::IconData {
        rgba,
        width: 256,
        height: 256,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Task {
    Merge,
    Extract,
    Delete,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    Tool,
    Settings,
}

enum Status {
    Info(String),
    Error(String),
    Note(String),
}

struct Papier {
    settings: Settings,
    applied_zoom: f32,
    screen: Screen,
    task: Task,
    files: Vec<PathBuf>,
    page_counts: Vec<Option<u32>>,
    pages: String,
    status: Option<Status>,
    rx: Option<Receiver<Result<pdfops::Outcome, Fail>>>,
    last_out: Option<PathBuf>,
}

fn count_pages(path: &Path) -> Option<u32> {
    let doc = lopdf::Document::load(path).ok()?;
    if doc.is_encrypted() {
        return None;
    }
    Some(doc.get_pages().len() as u32)
}

/// Phrase lisible à partir d'une erreur de `pdfops`, dans la langue courante.
fn fail_text(s: &Strings, fail: &Fail) -> String {
    match fail {
        Fail::NotPdf(name) => fill(s.p_not_pdf, &[("name", name.clone())]),
        Fail::Encrypted(name) => fill(s.p_encrypted, &[("name", name.clone())]),
        Fail::Unreadable(name, error) => fill(
            s.p_unreadable,
            &[("name", name.clone()), ("error", error.clone())],
        ),
        Fail::Structure => s.p_structure.to_string(),
        Fail::Write(error) => fill(s.p_write, &[("error", error.clone())]),
        Fail::TooFew => s.p_too_few.to_string(),
        Fail::NoPages => s.p_no_pages.to_string(),
        Fail::WouldEraseAll => s.p_erase_all.to_string(),
    }
}

/// Phrase de réussite, suivie de la taille du fichier écrit.
fn done_text(s: &Strings, outcome: &pdfops::Outcome) -> String {
    let base = match &outcome.done {
        Done::Merged { files, pages } => fill(
            s.p_merged,
            &[("files", files.to_string()), ("pages", pages.to_string())],
        ),
        Done::Extracted { kept, total } => fill(
            s.p_extracted,
            &[("kept", kept.to_string()), ("total", total.to_string())],
        ),
        Done::ExtractedAll { total } => {
            fill(s.p_extracted_all, &[("total", total.to_string())])
        }
        Done::Deleted {
            removed,
            kept,
            total,
        } => fill(
            s.p_deleted,
            &[
                ("removed", removed.to_string()),
                ("kept", kept.to_string()),
                ("total", total.to_string()),
            ],
        ),
    };
    format!("{base} — {}", size_text(s, outcome.size))
}

/// Taille lisible dans la langue courante : « 1,2 Mo », « 930 KB »…
fn size_text(s: &Strings, bytes: u64) -> String {
    let b = bytes as f64;
    if b < 1024.0 {
        format!("{} {}", bytes, s.unit_b)
    } else if b < 1024.0 * 1024.0 {
        format!("{:.0} {}", b / 1024.0, s.unit_kb)
    } else {
        format!("{:.1} {}", b / (1024.0 * 1024.0), s.unit_mb)
    }
}

impl Papier {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install_fonts(&cc.egui_ctx);
        style(&cc.egui_ctx);
        // Fichiers passés en argument (glisser sur l'exe, ou ligne de commande).
        let files: Vec<PathBuf> = std::env::args_os()
            .skip(1)
            .map(PathBuf::from)
            .filter(|p| {
                p.is_file()
                    && p.extension()
                        .map(|e| e.to_string_lossy().eq_ignore_ascii_case("pdf"))
                        .unwrap_or(false)
            })
            .collect();
        let page_counts = files.iter().map(|p| count_pages(p)).collect();
        let settings = Settings::load();
        let zoom = settings.zoom();
        cc.egui_ctx.set_zoom_factor(zoom);
        Self {
            settings,
            applied_zoom: zoom,
            screen: Screen::Tool,
            task: Task::Merge,
            files,
            page_counts,
            pages: "1-".to_string(),
            status: None,
            rx: None,
            last_out: None,
        }
    }

    fn strings(&self) -> &'static Strings {
        self.settings.lang.strings()
    }

    fn set_lang(&mut self, lang: Lang) {
        if self.settings.lang != lang {
            self.settings.lang = lang;
            self.settings.save();
        }
    }

    fn add_paths(&mut self, paths: Vec<PathBuf>) {
        let mut ignored = 0usize;
        for path in paths {
            let is_pdf = path
                .extension()
                .map(|e| e.to_string_lossy().eq_ignore_ascii_case("pdf"))
                .unwrap_or(false);
            if !is_pdf {
                ignored += 1;
                continue;
            }
            if !self.files.iter().any(|f| f == &path) {
                let count = count_pages(&path);
                self.files.push(path);
                self.page_counts.push(count);
            }
        }
        if ignored > 0 {
            let s = self.strings();
            self.status = Some(Status::Error(fill(
                s.p_ignored,
                &[("count", ignored.to_string())],
            )));
        }
    }

    fn clear_files(&mut self) {
        self.files.clear();
        self.page_counts.clear();
        self.status = None;
    }

    fn pick_files(&mut self) {
        if let Some(picked) = rfd::FileDialog::new()
            .add_filter("PDF", &["pdf"])
            .pick_files()
        {
            self.add_paths(picked);
        }
    }

    fn total_pages(&self) -> u32 {
        self.page_counts.iter().flatten().sum()
    }

    /// Nom du fichier proposé, propre à la langue.
    fn default_name(&self, task: Task) -> String {
        let s = self.strings();
        match task {
            Task::Merge => s.default_merge.to_string(),
            Task::Extract => format!("{}{}.pdf", pdfops::stem(&self.files[0]), s.suffix_extract),
            Task::Delete => format!("{}{}.pdf", pdfops::stem(&self.files[0]), s.suffix_delete),
        }
    }

    /// Dossier de sortie selon les réglages. `None` = l'utilisateur a annulé.
    fn target_path(&self, name: String) -> Option<PathBuf> {
        let folder = match self.settings.output {
            Output::Ask => None,
            Output::Same => self.files[0].parent().map(|p| p.to_path_buf()),
            Output::Fixed => self.settings.folder.clone(),
        };

        match folder {
            Some(dir) => Some(unique_path(&dir.join(name))),
            None => {
                let mut dialog = rfd::FileDialog::new()
                    .add_filter("PDF", &["pdf"])
                    .set_file_name(name);
                if let Some(dir) = self.files[0].parent() {
                    dialog = dialog.set_directory(dir);
                }
                dialog.save_file()
            }
        }
    }

    fn start(&mut self, ctx: &egui::Context) {
        let s = self.strings();
        let task = self.task;

        if self.files.is_empty() {
            let msg = if task == Task::Merge { s.need_two } else { s.need_one };
            self.status = Some(Status::Error(msg.to_string()));
            return;
        }
        if task == Task::Merge && self.files.len() < 2 {
            self.status = Some(Status::Error(s.need_two.to_string()));
            return;
        }

        if task != Task::Merge {
            if let Ok(doc) = lopdf::Document::load(&self.files[0]) {
                let n = doc.get_pages().len() as u32;
                if pdfops::parse_pages(&self.pages, n).is_err() {
                    self.status = Some(Status::Error(s.p_bad_pages.to_string()));
                    return;
                }
            }
        }

        let name = self.default_name(task);
        let Some(out) = self.target_path(name) else { return };

        let files = self.files.clone();
        let pages = self.pages.clone();
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        self.rx = Some(rx);
        self.status = None;

        std::thread::spawn(move || {
            let result = match task {
                Task::Merge => pdfops::merge(&files, &out),
                Task::Extract => pdfops::extract(&files[0], &pages, &out),
                Task::Delete => pdfops::delete_pages(&files[0], &pages, &out),
            };
            let _ = tx.send(result);
            ctx.request_repaint();
        });
    }
}

/// `dossier\nom.pdf` existant -> `dossier\nom (2).pdf`, etc. Jamais d'écrasement muet.
fn unique_path(path: &Path) -> PathBuf {
    if !path.exists() {
        return path.to_path_buf();
    }
    let parent = path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "document".to_string());
    let ext = path
        .extension()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "pdf".to_string());
    for n in 2..1000 {
        let candidate = parent.join(format!("{stem} ({n}).{ext}"));
        if !candidate.exists() {
            return candidate;
        }
    }
    path.to_path_buf()
}

fn load_font(fonts: &mut egui::FontDefinitions, name: &str, bytes: &'static [u8], family: FontFamily) {
    fonts
        .font_data
        .insert(name.to_owned(), Arc::new(egui::FontData::from_static(bytes)));
    fonts
        .families
        .entry(family)
        .or_default()
        .insert(0, name.to_owned());
}

// Polices embarquées : l'exe reste un seul fichier, sans rien installer.
const ARCHIVO_REGULAR: &[u8] = include_bytes!("../assets/fonts/Archivo-Regular.ttf");
const ARCHIVO_MEDIUM: &[u8] = include_bytes!("../assets/fonts/Archivo-Medium.ttf");
const ARCHIVO_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Archivo-SemiBold.ttf");

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    load_font(&mut fonts, "archivo", ARCHIVO_REGULAR, FontFamily::Proportional);
    load_font(&mut fonts, "archivo-medium", ARCHIVO_MEDIUM, medium());
    load_font(&mut fonts, "archivo-semibold", ARCHIVO_SEMIBOLD, semibold());

    // Geist Mono côté web ; Cascadia Mono est la plus proche sous Windows.
    for candidate in ["CascadiaMono.ttf", "consola.ttf"] {
        if let Ok(bytes) = std::fs::read(format!("C:\\Windows\\Fonts\\{candidate}")) {
            fonts
                .font_data
                .insert("mono-ui".to_owned(), Arc::new(egui::FontData::from_owned(bytes)));
            fonts
                .families
                .entry(FontFamily::Monospace)
                .or_default()
                .insert(0, "mono-ui".to_owned());
            break;
        }
    }

    ctx.set_fonts(fonts);
}

fn style(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::light();
    visuals.panel_fill = BG;
    visuals.window_fill = RAISED;
    visuals.extreme_bg_color = RAISED;
    visuals.faint_bg_color = SUNKEN;
    visuals.override_text_color = Some(INK);
    visuals.hyperlink_color = ACCENT_INK;
    visuals.selection.bg_fill = Color32::from_rgba_premultiplied(0x09, 0x18, 0x30, 0x30);
    visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT);

    for widget in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.fg_stroke.color = INK;
        widget.fg_stroke.width = 1.0;
        widget.corner_radius = CornerRadius::ZERO;
    }
    visuals.widgets.noninteractive.fg_stroke.color = MUTED;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, LINE);
    visuals.widgets.inactive.weak_bg_fill = RAISED;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, LINE);
    visuals.widgets.hovered.weak_bg_fill = SUNKEN;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, LINE_STRONG);
    visuals.widgets.active.weak_bg_fill = SUNKEN;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, INK);
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    style.spacing.interact_size.y = 26.0;
    style.text_styles.insert(egui::TextStyle::Heading, FontId::new(22.0, semibold()));
    style.text_styles.insert(egui::TextStyle::Body, FontId::new(13.0, FontFamily::Proportional));
    style.text_styles.insert(egui::TextStyle::Button, FontId::new(12.0, FontFamily::Proportional));
    style.text_styles.insert(egui::TextStyle::Small, FontId::new(11.0, FontFamily::Proportional));
    ctx.set_style(style);
}

/// Étiquette mono majuscule, comme les libellés d'ArtCraft.
fn label_mono(ui: &mut egui::Ui, text: &str, size: f32, color: Color32) {
    ui.label(RichText::new(text.to_uppercase()).font(mono(size)).color(color));
}

/// Bouton d'action principale : bloc noir, texte papier.
fn primary(ui: &mut egui::Ui, label: &str, enabled: bool, width: f32) -> bool {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(width, 36.0),
        if enabled { Sense::click() } else { Sense::hover() },
    );
    let hovered = enabled && response.hovered();
    let painter = ui.painter();
    let fill = if !enabled {
        SUNKEN
    } else if hovered {
        Color32::from_rgb(0x2A, 0x2A, 0x31)
    } else {
        INK
    };
    painter.rect_filled(rect, CornerRadius::ZERO, fill);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label.to_uppercase(),
        mono(11.0),
        if enabled { PAPER } else { FAINT },
    );
    enabled && response.clicked()
}

/// Bouton secondaire : papier + filet, texte mono.
fn secondary(ui: &mut egui::Ui, label: &str) -> bool {
    let text = RichText::new(label.to_uppercase())
        .font(mono(10.0))
        .color(INK);
    ui.add(
        egui::Button::new(text)
            .fill(RAISED)
            .stroke(Stroke::new(1.0_f32, LINE_STRONG))
            .corner_radius(CornerRadius::ZERO)
            .min_size(egui::vec2(0.0, 28.0)),
    )
    .clicked()
}

/// Pastille de choix : mono majuscules, encre pleine quand elle est active.
fn chip(ui: &mut egui::Ui, label: &str, active: bool) -> bool {
    let text = RichText::new(label.to_uppercase())
        .font(mono(10.0))
        .color(if active { PAPER } else { MUTED });
    ui.add(
        egui::Button::new(text)
            .fill(if active { INK } else { Color32::TRANSPARENT })
            .stroke(if active {
                Stroke::NONE
            } else {
                Stroke::new(1.0_f32, LINE)
            })
            .corner_radius(CornerRadius::ZERO)
            .min_size(egui::vec2(0.0, 26.0)),
    )
    .clicked()
}

/// Interrupteur carré : plein et coché quand il est actif, filet sinon.
fn toggle(ui: &mut egui::Ui, on: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), Sense::click());
    let painter = ui.painter();
    if on {
        painter.rect_filled(rect, CornerRadius::ZERO, INK);
        let c = rect.center();
        painter.line_segment(
            [egui::pos2(c.x - 4.0, c.y), egui::pos2(c.x - 1.0, c.y + 3.0)],
            Stroke::new(1.6_f32, PAPER),
        );
        painter.line_segment(
            [egui::pos2(c.x - 1.0, c.y + 3.0), egui::pos2(c.x + 4.5, c.y - 3.5)],
            Stroke::new(1.6_f32, PAPER),
        );
    } else {
        painter.rect_filled(rect, CornerRadius::ZERO, RAISED);
        painter.rect_stroke(
            rect,
            CornerRadius::ZERO,
            Stroke::new(1.0_f32, if response.hovered() { LINE_STRONG } else { LINE }),
            egui::StrokeKind::Inside,
        );
    }
    response.clicked()
}

#[derive(Clone, Copy, PartialEq)]
enum Icon {
    Remove,
    Up,
    Down,
}

/// Petites icônes dessinées (flèches, croix) : aucun glyphe système manquant.
fn icon_button(ui: &mut egui::Ui, icon: Icon, tooltip: &str, enabled: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(24.0, 24.0),
        if enabled { Sense::click() } else { Sense::hover() },
    );
    let hovered = enabled && response.hovered();
    let painter = ui.painter();
    if hovered {
        painter.rect_filled(rect, CornerRadius::ZERO, SUNKEN);
    }
    let color = if !enabled {
        FAINT
    } else if hovered {
        INK
    } else {
        MUTED
    };
    let c = rect.center();
    let stroke = Stroke::new(1.2_f32, color);
    match icon {
        Icon::Remove => {
            painter.line_segment(
                [egui::pos2(c.x - 3.5, c.y - 3.5), egui::pos2(c.x + 3.5, c.y + 3.5)],
                stroke,
            );
            painter.line_segment(
                [egui::pos2(c.x - 3.5, c.y + 3.5), egui::pos2(c.x + 3.5, c.y - 3.5)],
                stroke,
            );
        }
        Icon::Up => {
            painter.line_segment([egui::pos2(c.x, c.y + 4.0), egui::pos2(c.x, c.y - 2.5)], stroke);
            painter.add(egui::Shape::convex_polygon(
                vec![
                    egui::pos2(c.x, c.y - 6.0),
                    egui::pos2(c.x - 3.0, c.y - 2.0),
                    egui::pos2(c.x + 3.0, c.y - 2.0),
                ],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Down => {
            painter.line_segment([egui::pos2(c.x, c.y - 4.0), egui::pos2(c.x, c.y + 2.5)], stroke);
            painter.add(egui::Shape::convex_polygon(
                vec![
                    egui::pos2(c.x, c.y + 6.0),
                    egui::pos2(c.x - 3.0, c.y + 2.0),
                    egui::pos2(c.x + 3.0, c.y + 2.0),
                ],
                color,
                Stroke::NONE,
            ));
        }
    }
    if enabled {
        response.on_hover_text(tooltip).clicked()
    } else {
        false
    }
}

/// Carte papier : fond surélevé, filet 1 px, angles droits.
fn card(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::default()
        .fill(RAISED)
        .stroke(Stroke::new(1.0_f32, LINE))
        .corner_radius(CornerRadius::ZERO)
        .inner_margin(Margin::symmetric(16, 14))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            add(ui);
        });
}

/// Titre + explication, sur deux lignes, à gauche d'un réglage.
fn setting_text(ui: &mut egui::Ui, title: &str, hint: &str) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        ui.label(RichText::new(title).size(13.0).color(INK));
        if !hint.is_empty() {
            ui.label(RichText::new(hint).size(11.0).color(FAINT));
        }
    });
}

impl eframe::App for Papier {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let zoom = self.settings.zoom();
        if (self.applied_zoom - zoom).abs() > 0.001 {
            ctx.set_zoom_factor(zoom);
            self.applied_zoom = zoom;
        }

        if let Some(rx) = &self.rx {
            match rx.try_recv() {
                Ok(Ok(outcome)) => {
                    let s = self.strings();
                    self.status = Some(Status::Info(done_text(s, &outcome)));
                    self.last_out = Some(outcome.path.clone());
                    self.rx = None;
                    if self.settings.auto_open {
                        open_file(&outcome.path);
                    }
                    if !self.settings.keep_list {
                        self.files.clear();
                        self.page_counts.clear();
                    }
                }
                Ok(Err(fail)) => {
                    let s = self.strings();
                    self.status = Some(Status::Error(fail_text(s, &fail)));
                    self.rx = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.rx = None,
            }
        }

        let mut dropped: Vec<PathBuf> = Vec::new();
        ctx.input(|i| {
            for file in &i.raw.dropped_files {
                if let Some(path) = &file.path {
                    dropped.push(path.clone());
                }
            }
        });
        if !dropped.is_empty() {
            self.add_paths(dropped);
        }

        let s = self.strings();
        let running = self.rx.is_some();

        // ---- en-tête ----------------------------------------------------------
        egui::TopBottomPanel::top("bandeau")
            .frame(
                egui::Frame::default()
                    .fill(RAISED)
                    .inner_margin(Margin::symmetric(16, 10)),
            )
            .show(ctx, |ui| {
                let line_y = ui.max_rect().bottom() + 10.0;
                ui.painter().hline(ui.max_rect().x_range(), line_y, Stroke::new(1.0_f32, LINE));

                ui.horizontal(|ui| {
                    ui.label(RichText::new("PAPIER").font(FontId::new(17.0, semibold())).color(INK));
                    let (sep, _) = ui.allocate_exact_size(egui::vec2(1.0, 16.0), Sense::hover());
                    ui.painter().vline(
                        sep.center().x,
                        sep.y_range(),
                        Stroke::new(1.0_f32, LINE_STRONG),
                    );
                    label_mono(ui, s.mono_tagline, 10.0, MUTED);

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        ui.label(
                            RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                                .font(mono(10.0))
                                .color(FAINT),
                        );
                        let settings_text = RichText::new(s.settings.to_uppercase())
                            .font(mono(10.0))
                            .color(MUTED);
                        let settings_button = egui::Button::new(settings_text)
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::new(1.0_f32, LINE))
                            .corner_radius(CornerRadius::ZERO)
                            .min_size(egui::vec2(0.0, 24.0));
                        if ui.add(settings_button).clicked() {
                            self.screen = Screen::Settings;
                            self.status = None;
                        }
                        let lang_text = RichText::new(self.settings.lang.tag())
                            .font(mono(10.0))
                            .color(INK);
                        let lang_button = egui::Button::new(lang_text)
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::new(1.0_f32, LINE_STRONG))
                            .corner_radius(CornerRadius::ZERO)
                            .min_size(egui::vec2(34.0, 24.0));
                        if ui.add(lang_button).on_hover_text(s.sec_language).clicked() {
                            self.screen = Screen::Settings;
                            self.status = None;
                        }
                    });
                });
            });

        // ---- pied -------------------------------------------------------------
        egui::TopBottomPanel::bottom("pied")
            .frame(
                egui::Frame::default()
                    .fill(RAISED)
                    .inner_margin(Margin::symmetric(16, 8)),
            )
            .show(ctx, |ui| {
                ui.painter().hline(
                    ui.max_rect().x_range(),
                    ui.max_rect().top() - 8.0,
                    Stroke::new(1.0_f32, LINE),
                );
                label_mono(ui, s.footer, 9.5, FAINT);
            });

        // ---- barre latérale ----------------------------------------------------
        egui::SidePanel::left("outils")
            .exact_width(236.0)
            .frame(
                egui::Frame::default()
                    .fill(BG)
                    .inner_margin(Margin::symmetric(12, 16)),
            )
            .show(ctx, |ui| {
                ui.painter().vline(
                    ui.max_rect().right() + 12.0,
                    ui.max_rect().y_range(),
                    Stroke::new(1.0_f32, LINE),
                );

                label_mono(ui, s.tools_label, 10.0, FAINT);
                ui.add_space(8.0);

                for (task, name) in [
                    (Task::Merge, s.merge),
                    (Task::Extract, s.extract),
                    (Task::Delete, s.delete),
                ] {
                    let selected = self.screen == Screen::Tool && self.task == task;
                    let (rect, response) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 32.0),
                        Sense::click(),
                    );
                    let painter = ui.painter();
                    if selected {
                        painter.rect_filled(rect, CornerRadius::ZERO, INK);
                    } else if response.hovered() {
                        painter.rect_filled(rect, CornerRadius::ZERO, SUNKEN);
                    }
                    painter.text(
                        egui::pos2(rect.left() + 10.0, rect.center().y),
                        Align2::LEFT_CENTER,
                        name.to_uppercase(),
                        mono(10.5),
                        if selected { PAPER } else { INK },
                    );
                    if response.clicked() {
                        self.screen = Screen::Tool;
                        self.task = task;
                        self.status = None;
                    }
                    ui.add_space(4.0);
                }

                ui.add_space(10.0);
                ui.painter().hline(
                    ui.max_rect().x_range(),
                    ui.cursor().top(),
                    Stroke::new(1.0_f32, LINE),
                );
                ui.add_space(10.0);

                let selected = self.screen == Screen::Settings;
                let (rect, response) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 32.0),
                    Sense::click(),
                );
                let painter = ui.painter();
                if selected {
                    painter.rect_filled(rect, CornerRadius::ZERO, INK);
                } else if response.hovered() {
                    painter.rect_filled(rect, CornerRadius::ZERO, SUNKEN);
                }
                painter.text(
                    egui::pos2(rect.left() + 10.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    s.settings.to_uppercase(),
                    mono(10.5),
                    if selected { PAPER } else { INK },
                );
                if response.clicked() {
                    self.screen = Screen::Settings;
                    self.status = None;
                }

                ui.add_space(12.0);
                card(ui, |ui| {
                    let desc = match (self.screen, self.task) {
                        (Screen::Settings, _) => s.settings_desc,
                        (_, Task::Merge) => s.merge_desc,
                        (_, Task::Extract) => s.extract_desc,
                        (_, Task::Delete) => s.delete_desc,
                    };
                    ui.label(RichText::new(desc).size(12.0).color(MUTED));
                });
            });

        // ---- zone de travail ---------------------------------------------------
        egui::CentralPanel::default()
            .frame(
                egui::Frame::default()
                    .fill(BG)
                    .inner_margin(Margin::symmetric(22, 18)),
            )
            .show(ctx, |ui| {
                if ui.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::O)) {
                    self.pick_files();
                }

                match self.screen {
                    Screen::Settings => {
                        self.settings_view(ui);
                    }
                    Screen::Tool => {
                        self.tool_view(ui, ctx, s, running);
                    }
                }
            });
    }
}

impl Papier {
    fn tool_view(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, s: &'static Strings, running: bool) {
        let total_pages = self.total_pages();

        let title = match self.task {
            Task::Merge => s.merge,
            Task::Extract => s.extract,
            Task::Delete => s.delete,
        };
        ui.label(RichText::new(title).font(FontId::new(23.0, semibold())).color(INK));
        ui.add_space(2.0);
        ui.label(RichText::new(s.tagline).size(12.5).color(MUTED));
        ui.add_space(16.0);

        card(ui, |ui| {
            ui.label(
                RichText::new(s.drop_hint)
                    .font(FontId::new(15.0, medium()))
                    .color(INK),
            );
            ui.label(RichText::new(s.drop_sub).size(12.0).color(MUTED));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if secondary(ui, s.browse) {
                    self.pick_files();
                }
                if !self.files.is_empty() && secondary(ui, s.clear) {
                    self.clear_files();
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    label_mono(ui, "Ctrl+O", 9.0, FAINT);
                });
            });
        });

        ui.add_space(18.0);

        // en-tête de la liste
        ui.horizontal(|ui| {
            label_mono(ui, s.files_label, 10.0, MUTED);
            if !self.files.is_empty() {
                label_mono(
                    ui,
                    &format!(
                        "{} {} · {} {}",
                        self.files.len(),
                        s.files_unit,
                        total_pages,
                        s.pages_unit
                    ),
                    9.5,
                    FAINT,
                );
            }
        });
        ui.add_space(6.0);

        let mut remove: Option<usize> = None;
        let mut swap: Option<(usize, usize)> = None;

        if self.files.is_empty() {
            card(ui, |ui| {
                ui.label(RichText::new(s.no_files).size(12.5).color(FAINT));
            });
        } else {
            egui::Frame::default()
                .fill(RAISED)
                .stroke(Stroke::new(1.0_f32, LINE))
                .corner_radius(CornerRadius::ZERO)
                .inner_margin(Margin::symmetric(14, 4))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    egui::ScrollArea::vertical()
                        .max_height(190.0)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            let count = self.files.len();
                            for index in 0..count {
                                if index > 0 {
                                    ui.separator();
                                }
                                let name = pdfops::file_name(&self.files[index]);
                                let size = std::fs::metadata(&self.files[index])
                                    .map(|m| size_text(s, m.len()))
                                    .unwrap_or_default();
                                let pages = self.page_counts[index]
                                    .map(|n| format!("{} {}", n, s.pages_unit))
                                    .unwrap_or_else(|| s.unknown_pages.to_string());
                                ui.horizontal(|ui| {
                                    ui.set_min_height(34.0);
                                    ui.label(
                                        RichText::new(format!("{:02}", index + 1))
                                            .font(mono(10.0))
                                            .color(FAINT),
                                    );
                                    ui.label(RichText::new(name).size(13.0).color(INK));
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if icon_button(ui, Icon::Remove, s.remove, true) {
                                                remove = Some(index);
                                            }
                                            if icon_button(ui, Icon::Down, s.down, index + 1 < count) {
                                                swap = Some((index, index + 1));
                                            }
                                            if icon_button(ui, Icon::Up, s.up, index > 0) {
                                                swap = Some((index, index - 1));
                                            }
                                            ui.add_space(6.0);
                                            ui.label(
                                                RichText::new(format!("{} · {}", pages, size))
                                                    .font(mono(9.5))
                                                    .color(MUTED),
                                            );
                                        },
                                    );
                                });
                            }
                        });
                });
        }

        if let Some(index) = remove {
            self.files.remove(index);
            if index < self.page_counts.len() {
                self.page_counts.remove(index);
            }
        }
        if let Some((a, b)) = swap {
            self.files.swap(a, b);
            if a < self.page_counts.len() && b < self.page_counts.len() {
                self.page_counts.swap(a, b);
            }
        }

        // plage de pages
        if self.task != Task::Merge {
            ui.add_space(16.0);
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    label_mono(ui, s.pages_label, 10.0, MUTED);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.pages)
                            .desired_width(140.0)
                            .font(mono(12.0)),
                    );
                    ui.label(RichText::new(s.pages_hint).size(11.0).color(FAINT));
                });
            });
        }

        // action
        ui.add_space(20.0);
        let (label, enabled) = match self.task {
            Task::Merge => (s.run_merge, self.files.len() >= 2),
            Task::Extract => (s.run_extract, !self.files.is_empty()),
            Task::Delete => (s.run_delete, !self.files.is_empty()),
        };
        let mut go = false;
        ui.horizontal(|ui| {
            go = primary(ui, label, enabled && !running, 230.0);
            if running {
                label_mono(ui, s.working, 10.0, ACCENT_INK);
            }
        });
        if go {
            self.start(ctx);
        }

        match &self.status {
            None => {}
            Some(Status::Note(text)) => {
                ui.add_space(8.0);
                ui.label(RichText::new(text).size(12.5).color(MUTED));
            }
            Some(Status::Info(text)) => {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let (dot, _) = ui.allocate_exact_size(egui::vec2(6.0, 6.0), Sense::hover());
                    ui.painter().rect_filled(dot, CornerRadius::ZERO, ACCENT);
                    ui.label(RichText::new(text).size(12.5).color(INK));
                });
                if let Some(path) = self.last_out.clone() {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if secondary(ui, s.open_pdf) {
                            open_file(&path);
                        }
                        if secondary(ui, s.open_folder) {
                            reveal(&path);
                        }
                    });
                }
            }
            Some(Status::Error(text)) => {
                ui.add_space(8.0);
                ui.label(RichText::new(text).size(12.5).color(DANGER));
            }
        }
    }

    fn settings_view(&mut self, ui: &mut egui::Ui) {
        let s = self.strings();

        ui.label(RichText::new(s.settings).font(FontId::new(23.0, semibold())).color(INK));
        ui.add_space(2.0);
        ui.label(RichText::new(s.settings_desc).size(12.5).color(MUTED));
        ui.add_space(18.0);

        egui::ScrollArea::vertical().show(ui, |ui| {
            // langue
            label_mono(ui, s.sec_language, 10.0, MUTED);
            ui.add_space(6.0);
            card(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                    for lang in Lang::ALL {
                        if chip(ui, lang.name(), self.settings.lang == lang) {
                            self.set_lang(lang);
                        }
                    }
                });
            });

            ui.add_space(14.0);

            // comportement
            label_mono(ui, s.sec_operation, 10.0, MUTED);
            ui.add_space(6.0);
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    setting_text(ui, s.auto_open, s.auto_open_hint);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if toggle(ui, self.settings.auto_open) {
                            self.settings.auto_open = !self.settings.auto_open;
                            self.settings.save();
                        }
                    });
                });
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    setting_text(ui, s.keep_list, s.keep_list_hint);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if toggle(ui, self.settings.keep_list) {
                            self.settings.keep_list = !self.settings.keep_list;
                            self.settings.save();
                        }
                    });
                });
            });

            ui.add_space(14.0);

            // dossier de sortie
            label_mono(ui, s.sec_output, 10.0, MUTED);
            ui.add_space(6.0);
            card(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                    if chip(ui, s.ask_folder, self.settings.output == Output::Ask) {
                        self.settings.output = Output::Ask;
                        self.settings.save();
                    }
                    if chip(ui, s.same_folder, self.settings.output == Output::Same) {
                        self.settings.output = Output::Same;
                        self.settings.save();
                    }
                    if chip(ui, s.fixed_folder, self.settings.output == Output::Fixed) {
                        self.settings.output = Output::Fixed;
                        if self.settings.folder.is_none() {
                            pick_folder(&mut self.settings);
                        }
                        self.settings.save();
                    }
                });

                if self.settings.output == Output::Fixed {
                    ui.add_space(10.0);
                    let folder_text = self.settings.folder.as_ref().map(|p| p.display().to_string());
                    ui.horizontal(|ui| {
                        match &folder_text {
                            Some(folder) => {
                                ui.label(RichText::new(folder).font(mono(10.0)).color(MUTED));
                            }
                            None => {
                                ui.label(RichText::new(s.no_folder).size(11.5).color(DANGER));
                            }
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if secondary(ui, s.choose_folder) {
                                pick_folder(&mut self.settings);
                                self.settings.save();
                            }
                        });
                    });
                }
            });

            ui.add_space(14.0);

            // affichage
            label_mono(ui, s.sec_display, 10.0, MUTED);
            ui.add_space(6.0);
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(s.scale_label).size(13.0).color(INK));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        for scale in SCALES.iter().rev() {
                            if chip(ui, &format!("{scale} %"), self.settings.scale == *scale) {
                                self.settings.scale = *scale;
                                self.settings.save();
                            }
                        }
                    });
                });
            });

            ui.add_space(18.0);

            if secondary(ui, s.reset) {
                self.settings = self.settings.reset_keeping_lang();
                self.settings.save();
                self.status = Some(Status::Note(s.reset_done.to_string()));
            }

            if let Some(Status::Note(text)) = &self.status {
                ui.add_space(8.0);
                ui.label(RichText::new(text).size(12.0).color(MUTED));
            }

            ui.add_space(20.0);
            ui.painter().hline(
                ui.max_rect().x_range(),
                ui.cursor().top(),
                Stroke::new(1.0_f32, LINE),
            );
            ui.add_space(10.0);

            label_mono(ui, s.sec_about, 10.0, MUTED);
            ui.add_space(6.0);
            let about = fill(
                s.about_text,
                &[("version", env!("CARGO_PKG_VERSION").to_string())],
            );
            ui.label(RichText::new(about).size(12.0).color(MUTED));
            ui.add_space(6.0);
            ui.hyperlink_to(
                RichText::new("github.com/Samkartel/papier").font(mono(10.0)),
                "https://github.com/Samkartel/papier",
            );
        });
    }
}

fn pick_folder(settings: &mut Settings) {
    if let Some(folder) = rfd::FileDialog::new().pick_folder() {
        settings.folder = Some(folder);
    }
}

fn reveal(path: &Path) {
    let arg = format!("/select,{}", path.display());
    let _ = std::process::Command::new("explorer").arg(arg).spawn();
}

fn open_file(path: &Path) {
    let _ = std::process::Command::new("explorer").arg(path).spawn();
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1020.0, 690.0])
            .with_min_inner_size([880.0, 600.0])
            .with_title("Papier")
            .with_icon(app_icon())
            .with_drag_and_drop(true),
        ..Default::default()
    };
    eframe::run_native(
        "Papier",
        options,
        Box::new(|cc| Ok(Box::new(Papier::new(cc)))),
    )
}
