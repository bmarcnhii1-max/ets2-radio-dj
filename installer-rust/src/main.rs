// ETS2 Radio DJ — установщик и лаунчер.
//
// Первый запуск (или --install): один экран установки с галочками, прогресс по шагам.
// Повторный запуск: компактное окно «радио работает», закрытие уводит в трей.
// Сервер живёт на pythonw — без окна консоли, автозапуск через Планировщик.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod proc;
mod tray;

use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui;

use proc::local_app_dir;
use tray::TrayCmd;

// bundle вшит в exe (build.rs пересобирает его перед каждой сборкой).
// Путь через переменную окружения из build.rs не нужен: zip лежит в корне репо,
// а этот файл — в installer-rust/src/, т.е. ровно на два уровня выше.
#[cfg(windows)]
static BUNDLE: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../ETS2RadioDJ_bundle.zip"));
#[cfg(not(windows))]
static BUNDLE: &[u8] = &[];

const STREAM_ENTRY: &str = "http://127.0.0.1:5000/radio.mp3|YT Automix DJ|Custom|RU|128|1";
const APP_VERSION: &str = "1.3.7";

// ---- Палитра: та же «Quiet mono», что в веб-панели ----
const BG: egui::Color32 = egui::Color32::from_rgb(0x0E, 0x0F, 0x11);
const SURFACE: egui::Color32 = egui::Color32::from_rgb(0x15, 0x16, 0x19);
const SURFACE_2: egui::Color32 = egui::Color32::from_rgb(0x1A, 0x1C, 0x20);
const HAIRLINE: egui::Color32 = egui::Color32::from_rgb(0x23, 0x25, 0x29);
const TEXT: egui::Color32 = egui::Color32::from_rgb(0xEC, 0xEC, 0xEE);
const MUTED: egui::Color32 = egui::Color32::from_rgb(0x9A, 0xA0, 0xA8);
const DIM: egui::Color32 = egui::Color32::from_rgb(0x63, 0x68, 0x6F);
const GREEN: egui::Color32 = egui::Color32::from_rgb(0x1D, 0xB9, 0x54);
const YELLOW: egui::Color32 = egui::Color32::from_rgb(0xD9, 0xA0, 0x3F);
const RED: egui::Color32 = egui::Color32::from_rgb(0xE5, 0x63, 0x6A);
const ON_WHITE: egui::Color32 = egui::Color32::from_rgb(0x0C, 0x0D, 0x0F);

const SPINNER: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

// ===================== СОСТОЯНИЕ =====================

#[derive(Clone, Copy, PartialEq, Eq)]
enum StepState { Pending, Active, Done, Warn, Fail }

#[derive(Clone)]
struct Step { state: StepState, detail: String }

impl Step {
    fn new() -> Self { Self { state: StepState::Pending, detail: String::new() } }
}

#[derive(Clone)]
struct Options {
    autostart: bool,
    shortcut: bool,
    widget: bool,
    game: bool,
}

impl Default for Options {
    fn default() -> Self { Self { autostart: true, shortcut: true, widget: true, game: true } }
}

struct InstallState {
    opts: Options,
    steps: [Step; 6],
    progress: f32,
    running: bool,
    done: bool,
    fail: bool,
    detail: String,
}

const STEP_NAMES: [&str; 6] = [
    "Файлы проекта",
    "Python и зависимости",
    "Автозапуск (без окна)",
    "Виджет Xbox Game Bar",
    "Радио в игре (live_streams.sii)",
    "Сервер в фоне",
];

impl InstallState {
    fn new() -> Self {
        Self {
            opts: Options::default(),
            steps: std::array::from_fn(|_| Step::new()),
            progress: 0.0,
            running: false,
            done: false,
            fail: false,
            detail: String::new(),
        }
    }
    fn mark(&mut self, idx: usize, state: StepState, detail: &str) {
        self.steps[idx].state = state;
        self.steps[idx].detail = detail.to_string();
        if matches!(state, StepState::Done | StepState::Warn) {
            self.progress = self.progress.max((idx + 1) as f32 / STEP_NAMES.len() as f32);
        }
    }
    fn reset(&mut self) {
        self.progress = 0.0;
        self.running = true;
        self.done = false;
        self.fail = false;
        self.detail.clear();
        for s in self.steps.iter_mut() { *s = Step::new(); }
        self.steps[0].state = StepState::Active;
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ServerStatus { Checking, Running, Starting, Failed }

struct Runtime {
    status: ServerStatus,
    update: Option<String>,
    minimized_to_tray: bool,
    // Выставил поток трея -> UI должен показать окно
    show_requested: bool,
}

// ===================== УСТАНОВКА =====================

fn extract_bundle(app_dir: &PathBuf) -> Result<String, String> {
    let n = proc::extract_bundle(BUNDLE, app_dir)?;
    Ok(format!("{APP_VERSION}: {n} файлов в AppData"))
}

fn ensure_python_deps(app_dir: &PathBuf) -> Result<String, String> {
    if proc::pythonw().is_none() {
        proc::run_hidden("winget", &[
            "install", "-e", "--id", "Python.Python.3.12",
            "--accept-package-agreements", "--accept-source-agreements",
        ]).map_err(|e| format!("winget: {e}"))?;
    }
    let (py, mut args) = proc::pythonw().ok_or("Python не установлен — постав с python.org")?;
    let real_py = py.replace("pythonw", "python");
    args.extend([
        "-m".into(), "pip".into(), "install".into(),
        "-r".into(), app_dir.join("requirements.txt").to_string_lossy().to_string(),
        "--quiet".into(), "--disable-pip-version-check".into(),
    ]);
    let refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    let code = proc::run_hidden(&real_py, &refs)?;
    if code != 0 { return Err(format!("pip завершился с ошибкой (код {code})")); }
    Ok("flask, yt-dlp, ytmusicapi".into())
}

fn install_widget(app_dir: &PathBuf) -> Result<(StepState, String), String> {
    let _ = proc::run_hidden("taskkill", &["/F", "/IM", "RadioWidget.exe"]);
    let manifest = app_dir.join("RadioWidget/AppPackages/RadioWidget_Registered/AppxManifest.xml");
    if !manifest.exists() {
        return Ok((StepState::Warn, "пакет виджета не в бандле".into()));
    }
    let ps = format!("Add-AppxPackage -Register '{}' -ForceApplicationShutdown",
        manifest.display().to_string().replace('\'', "''"));
    let _ = proc::run_hidden("powershell", &["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &ps])?;
    let ok = proc::output_hidden("powershell", &[
        "-NoProfile", "-Command",
        "if (Get-AppxPackage -Name RadioWidget) { 'yes' } else { 'no' }",
    ]).map(|s| s.trim() == "yes").unwrap_or(false);
    Ok(if ok {
        (StepState::Done, "виджет в Win+G".into())
    } else {
        (StepState::Warn, "не зарегистрировался (нужен Win10/11)".into())
    })
}

fn inject_into_game() -> (StepState, String) {
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Ok(up) = std::env::var("USERPROFILE") {
        roots.push(PathBuf::from(up).join("Documents"));
    }
    if let Ok(od) = std::env::var("OneDrive") {
        let p = PathBuf::from(od).join("Documents");
        if p.exists() { roots.push(p); }
    }
    let mut done: Vec<&str> = Vec::new();
    for root in roots {
        for (dir, label) in [("Euro Truck Simulator 2", "ETS2"), ("American Truck Simulator", "ATS")] {
            let sii = root.join(dir).join("live_streams.sii");
            if !sii.exists() { continue; }
            let text = std::fs::read_to_string(&sii).unwrap_or_default();
            if text.contains(STREAM_ENTRY) { done.push(label); continue; }
            let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
            let mut inserted = false;
            for i in 0..lines.len() {
                let trimmed = lines[i].trim_start();
                if trimmed.starts_with("live_streams:") && trimmed.contains('(') && !inserted {
                    let num: String = trimmed.chars().skip_while(|c| *c != '(').skip(1)
                        .take_while(|c| c.is_ascii_digit()).collect();
                    if let Ok(n) = num.parse::<i32>() {
                        lines[i] = lines[i].replacen(&format!("({num}"), &format!("({}", n + 1), 1);
                    }
                    lines.insert(i + 1, format!("\t.stream_data[]: \"{STREAM_ENTRY}\","));
                    inserted = true;
                }
            }
            if !inserted {
                if let Some(i) = lines.iter().rposition(|l| l.contains("stream_data[]:")) {
                    lines.insert(i + 1, format!("\t.stream_data[]: \"{STREAM_ENTRY}\","));
                    inserted = true;
                }
            }
            if !inserted { continue; }
            let mut out = lines.join("\n");
            if text.contains("\r\n") { out = out.replace('\n', "\r\n"); }
            std::fs::copy(&sii, sii.with_extension("sii.bak")).ok();
            if std::fs::write(&sii, out).is_ok() { done.push(label); }
        }
    }
    if done.is_empty() {
        (StepState::Warn, "игра не найдена — пропиши в настройках панели".into())
    } else {
        (StepState::Done, format!("прописано: {}", done.join(", ")))
    }
}

fn run_install(state: Arc<Mutex<InstallState>>) {
    let app_dir = local_app_dir();
    let opts = { let mut st = state.lock().unwrap(); st.reset(); st.opts.clone() };

    let result: Result<(), String> = (|| {
        // 1. файлы
        let d = extract_bundle(&app_dir)?;
        state.lock().unwrap().mark(0, StepState::Done, &d);

        // 2. python + зависимости
        state.lock().unwrap().mark(1, StepState::Active, "");
        let d = ensure_python_deps(&app_dir)?;
        state.lock().unwrap().mark(1, StepState::Done, &d);

        // 3. автозапуск
        state.lock().unwrap().mark(2, StepState::Active, "");
        if opts.autostart {
            // Сначала кладём лаунчер в app_dir: иначе автозапуск в первый
            // раз пропишет pythonw server.py без трея и супервизора.
            let deployed = proc::deploy_launcher(&app_dir);
            match deployed.and_then(|()| proc::enable_autostart(&app_dir)) {
                Ok(()) => state.lock().unwrap().mark(2, StepState::Done, "при входе в Windows"),
                Err(e) => state.lock().unwrap().mark(2, StepState::Warn, &e),
            }
        } else {
            proc::disable_autostart();
            state.lock().unwrap().mark(2, StepState::Done, "выключен");
        }

        // 4. виджет
        if opts.widget {
            state.lock().unwrap().mark(3, StepState::Active, "");
            let (s, d) = install_widget(&app_dir)?;
            state.lock().unwrap().mark(3, s, &d);
        } else {
            state.lock().unwrap().mark(3, StepState::Warn, "пропущен");
        }

        // 5. игра
        if opts.game {
            state.lock().unwrap().mark(4, StepState::Active, "");
            let (s, d) = inject_into_game();
            state.lock().unwrap().mark(4, s, &d);
        } else {
            state.lock().unwrap().mark(4, StepState::Warn, "пропущен");
        }

        // 6. сервер
        state.lock().unwrap().mark(5, StepState::Active, "");
        if proc::server_up() { proc::kill_server(); std::thread::sleep(Duration::from_millis(400)); }
        proc::spawn_server(&app_dir)?;
        let mut up = proc::server_up();
        for _ in 0..40 {
            if up { break; }
            std::thread::sleep(Duration::from_millis(250));
            up = proc::server_up();
        }
        let d2 = if up { "http://127.0.0.1:5000" } else { "не поднялся — смотри server.log" };
        state.lock().unwrap().mark(5, if up { StepState::Done } else { StepState::Warn }, d2);

        if opts.shortcut {
            proc::desktop_shortcut(&app_dir).map_err(|e| format!("ярлык: {e}"))?;
        }
        Ok(())
    })();

    let mut st = state.lock().unwrap();
    st.running = false;
    st.done = true;
    st.progress = if result.is_err() { st.progress.max(0.99) } else { 1.0 };
    if let Err(e) = result {
        st.fail = true;
        st.detail = e;
        if let Some(i) = st.steps.iter().position(|s| s.state == StepState::Active) {
            st.steps[i].state = StepState::Fail;
        }
    }
}

// ===================== НАДЗИРАТЕЛЬ =====================

fn supervisor(rt: Arc<Mutex<Runtime>>, app_dir: PathBuf) {
    let mut last = Instant::now() - Duration::from_secs(30);
    loop {
        if proc::server_up() {
            rt.lock().unwrap().status = ServerStatus::Running;
        } else if last.elapsed() > Duration::from_secs(5) {
            rt.lock().unwrap().status = ServerStatus::Starting;
            last = Instant::now();
            let ok = proc::spawn_server(&app_dir).is_ok();
            let mut up = proc::server_up();
            for _ in 0..16 {
                if up { break; }
                std::thread::sleep(Duration::from_millis(300));
                up = proc::server_up();
            }
            rt.lock().unwrap().status = if up {
                ServerStatus::Running
            } else if ok {
                ServerStatus::Starting
            } else {
                ServerStatus::Failed
            };
        }
        std::thread::sleep(Duration::from_millis(1500));
    }
}

fn update_check(rt: Arc<Mutex<Runtime>>) {
    loop {
        std::thread::sleep(Duration::from_secs(4));
        let out = proc::output_hidden("powershell", &[
            "-NoProfile", "-Command",
            "(Invoke-RestMethod -Uri 'https://api.github.com/repos/bmarcnhii-max/ets2-radio-dj/releases/latest' -TimeoutSec 10).tag_name",
        ]);
        if let Some(tag) = out {
            if tag.starts_with('v') && newer(&tag, APP_VERSION) {
                rt.lock().unwrap().update = Some(tag);
            }
        }
        std::thread::sleep(Duration::from_secs(6 * 3600));
    }
}


#[cfg(test)]
mod version_tests {
    use super::{newer, APP_VERSION};

    #[test]
    fn release_v137_matches_internal_version() {
        assert!(!newer("v1.3.7", APP_VERSION));
        assert!(!newer("v1.3.6", APP_VERSION));
        assert_eq!(APP_VERSION, "1.3.7");
        assert!(newer("v1.3.0", "1.2"));













    }

    #[test]
    fn previous_release_v111_is_older_than_internal_version() {
        assert!(!newer("v1.1.1", APP_VERSION));
    }

    #[test]
    fn version_comparison_rejects_malformed_and_prerelease_versions() {
        assert!(!newer("garbage", "1.2.0"));
        assert!(!newer("v1.x.2", "1.2.0"));
        assert!(!newer("v1.2.0-rc.1", "1.2.0"));
    }
}

fn newer(a: &str, b: &str) -> bool {
    fn parse(v: &str) -> Option<(Vec<u64>, bool)> {
        let v = v.trim();
        let v = v.strip_prefix('v').unwrap_or(v);
        let (core, prerelease) = match v.split_once('-') {
            Some((core, _)) => (core, true),
            None => (v, false),
        };
        let parts = core
            .split('.')
            .map(str::parse::<u64>)
            .collect::<Result<Vec<_>, _>>()
            .ok()?;
        if parts.is_empty() {
            return None;
        }
        Some((parts, prerelease))
    }

    let (Some((mut x, x_prerelease)), Some((mut y, y_prerelease))) = (parse(a), parse(b)) else {
        return false;
    };
    let width = x.len().max(y.len());
    x.resize(width, 0);
    y.resize(width, 0);
    match x.cmp(&y) {
        std::cmp::Ordering::Greater => true,
        std::cmp::Ordering::Less => false,
        std::cmp::Ordering::Equal => y_prerelease && !x_prerelease,
    }
}

// ===================== ОБЩИЕ ЭЛЕМЕНТЫ =====================

fn apply_style(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    style.visuals.dark_mode = true;
    style.visuals.panel_fill = BG;
    style.visuals.window_fill = BG;
    style.visuals.extreme_bg_color = SURFACE_2;
    style.visuals.widgets.noninteractive.bg_fill = BG;
    style.visuals.widgets.inactive.bg_fill = SURFACE_2;
    style.visuals.widgets.inactive.weak_bg_fill = SURFACE_2;
    style.visuals.widgets.hovered.bg_fill = SURFACE;
    style.visuals.widgets.hovered.weak_bg_fill = SURFACE;
    style.visuals.widgets.active.bg_fill = SURFACE;
    style.visuals.widgets.active.weak_bg_fill = SURFACE;
    style.visuals.selection.bg_fill = GREEN.gamma_multiply(0.35);
    style.visuals.hyperlink_color = TEXT;
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    ctx.set_style(style);
}

fn header(ui: &mut egui::Ui, subtitle: &str) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(egui::vec2(34.0_f32, 34.0), egui::Sense::hover());
        let p = ui.painter();
        p.circle_filled(r.center(), 17.0, SURFACE);
        p.circle_stroke(r.center(), 17.0, egui::Stroke::new(1.0_f32, HAIRLINE));
        p.circle_filled(r.center(), 3.5, GREEN);
        ui.add_space(6.0);
        ui.vertical(|ui| {
            ui.label(egui::RichText::new("ETS2 Radio DJ").size(16.0_f32).strong().color(TEXT));
            ui.label(egui::RichText::new(subtitle).size(11.0).color(DIM));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(egui::RichText::new(format!("v{APP_VERSION}")).size(10.5).color(DIM).monospace());
        });
    });
}

fn primary_button(text: &str, w: f32, enabled: bool) -> egui::Button<'static> {
    egui::Button::new(
        egui::RichText::new(text.to_string()).size(13.5).strong()
            .color(if enabled { ON_WHITE } else { DIM }),
    )
    .min_size(egui::vec2(w, 40.0))
    .fill(if enabled { TEXT } else { SURFACE_2 })
    .rounding(9.0_f32)
}

fn ghost_button(text: &str, w: f32, enabled: bool) -> egui::Button<'static> {
    egui::Button::new(
        egui::RichText::new(text.to_string()).size(13.0)
            .color(if enabled { TEXT } else { DIM }),
    )
    .min_size(egui::vec2(w, 40.0))
    .fill(SURFACE_2)
    .rounding(9.0)
}

fn status_dot(ui: &mut egui::Ui, color: egui::Color32, label: &str, strong: bool) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
        ui.painter().circle_filled(r.center(), 4.0, color);
        ui.add_space(2.0);
        let mut t = egui::RichText::new(label).size(13.0).color(if strong { color } else { MUTED });
        if strong { t = t.strong(); }
        ui.label(t);
    });
}

fn step_marker(p: &egui::Painter, c: egui::Pos2, state: StepState, spinner: &str) {
    match state {
        StepState::Pending => { p.circle_stroke(c, 7.0, egui::Stroke::new(1.2, HAIRLINE)); }
        StepState::Active => {
            p.circle_stroke(c, 7.0, egui::Stroke::new(1.2, GREEN));
            p.text(c, egui::Align2::CENTER_CENTER, spinner, egui::FontId::proportional(10.5), GREEN);
        }
        StepState::Done => {
            p.circle_filled(c, 7.0, GREEN);
            p.text(c, egui::Align2::CENTER_CENTER, "✓", egui::FontId::proportional(9.5), ON_WHITE);
        }
        StepState::Warn => {
            p.circle_stroke(c, 7.0, egui::Stroke::new(1.4, YELLOW));
            p.text(c, egui::Align2::CENTER_CENTER, "!", egui::FontId::proportional(10.0), YELLOW);
        }
        StepState::Fail => {
            p.circle_filled(c, 7.0, RED);
            p.text(c, egui::Align2::CENTER_CENTER, "✕", egui::FontId::proportional(9.0), ON_WHITE);
        }
    }
}

fn spinner_now() -> &'static str {
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_millis()).unwrap_or(0);
    SPINNER[(ms / 90) as usize % SPINNER.len()]
}

// ===================== УСТАНОВЩИК =====================

struct InstallerApp {
    state: Arc<Mutex<InstallState>>,
    auto_start: bool,
    started: bool,
}

impl eframe::App for InstallerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // --auto: установка стартует без нажатия (для проверки и для тихой переустановки)
        if self.auto_start && !self.started {
            self.started = true;
            let s = self.state.clone();
            std::thread::spawn(move || run_install(s));
        }
        let (running, done, fail) = {
            let st = self.state.lock().unwrap();
            (st.running, st.done, st.fail)
        };
        if running { ctx.request_repaint_after(Duration::from_millis(100)); }
        let spinner = spinner_now();

        egui::TopBottomPanel::bottom("actions")
            .exact_height(72.0)
            .frame(egui::Frame::none().fill(BG).stroke(egui::Stroke::new(1.0, HAIRLINE)))
            .show(ctx, |ui| {
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    ui.add_space(20.0);
                    let label = if done && !fail { "Установить заново" } else { "Установить" };
                    if ui.add_enabled(!running, primary_button(label, 190.0, !running)).clicked() {
                        let s = self.state.clone();
                        std::thread::spawn(move || run_install(s));
                    }
                    if ui.add_enabled(!running && done && !fail, ghost_button("Открыть панель", 150.0, !running && done && !fail)).clicked() {
                        proc::open_url("http://127.0.0.1:5000");
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_space(20.0);
                        if ui.add(ghost_button("Закрыть", 90.0, true)).clicked() {
                            std::process::exit(0);
                        }
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    egui::Frame::none().inner_margin(egui::Margin::symmetric(20.0, 18.0)).show(ui, |ui| {
                        header(ui, "Установка · один экран, дальше всё само");
                        ui.add_space(16.0);

                        let mut st = self.state.lock().unwrap();

                        // --- Варианты установки ---
                        egui::Frame::none()
                            .fill(SURFACE)
                            .rounding(12.0)
                            .stroke(egui::Stroke::new(1.0, HAIRLINE))
                            .inner_margin(egui::Margin::symmetric(16.0, 14.0))
                            .show(ui, |ui| {
                                ui.label(egui::RichText::new("Что установить").size(12.0).color(MUTED).strong());
                                ui.add_space(6.0);
                                let mut o = st.opts.clone();
                                ui.add_enabled_ui(!st.running, |ui| {
                                    ui.checkbox(&mut o.autostart, "Запускать сервер при входе в Windows (в фоне, без окна)");
                                    ui.checkbox(&mut o.shortcut, "Ярлык на рабочем столе");
                                    ui.checkbox(&mut o.widget, "Виджет Xbox Game Bar (Win+G)");
                                    ui.checkbox(&mut o.game, "Прописать радио в live_streams.sii игры");
                                });
                                st.opts = o;
                                ui.add_space(2.0);
                                ui.label(egui::RichText::new(
                                    "SDK не нужен: сервер — фоновая задача pythonw, трей следит за ним."
                                ).size(10.5).color(DIM));
                            });

                        ui.add_space(12.0);

                        // --- Шаги ---
                        egui::Frame::none()
                            .fill(SURFACE)
                            .rounding(12.0)
                            .stroke(egui::Stroke::new(1.0, HAIRLINE))
                            .inner_margin(egui::Margin::symmetric(16.0, 12.0))
                            .show(ui, |ui| {
                                for (i, step) in st.steps.iter().enumerate() {
                                    ui.horizontal(|ui| {
                                        let (r, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
                                        step_marker(ui.painter(), r.center(), step.state, spinner);
                                        let color = match step.state {
                                            StepState::Pending => DIM,
                                            StepState::Warn => YELLOW,
                                            StepState::Fail => RED,
                                            _ => TEXT,
                                        };
                                        ui.label(egui::RichText::new(STEP_NAMES[i]).size(12.5).color(color));
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if !step.detail.is_empty() && step.state != StepState::Pending {
                                                ui.add(egui::Label::new(
                                                    egui::RichText::new(step.detail.clone()).size(10.5).color(DIM)
                                                ).truncate(true));
                                            }
                                        });
                                    });
                                    ui.add_space(4.0);
                                }
                            });

                        ui.add_space(10.0);

                        // --- Прогресс ---
                        let (bar, _) = ui.allocate_exact_size(
                            egui::vec2(ui.available_width(), 4.0), egui::Sense::hover());
                        ui.painter().rect_filled(bar, 2.0, SURFACE_2);
                        if st.progress > 0.0 {
                            ui.painter().rect_filled(
                                egui::Rect::from_min_size(bar.min,
                                    egui::vec2(bar.width() * st.progress.min(1.0), 4.0)),
                                2.0, if st.fail { RED } else { GREEN });
                        }

                        ui.add_space(10.0);
                        if st.fail {
                            status_dot(ui, RED, &format!("Ошибка: {}", st.detail), true);
                        } else if st.done {
                            status_dot(ui, GREEN, "Готово. Радио в игре: Custom → YT Automix DJ", true);
                        } else if st.running {
                            let idx = st.steps.iter().position(|s| s.state == StepState::Active).unwrap_or(0);
                            status_dot(ui, YELLOW, &format!("{} {}", spinner, STEP_NAMES[idx]), false);
                        } else {
                            status_dot(ui, DIM, "Готов к установке", false);
                        }
                    });
                });
            });
    }
}

// ===================== ЛАУНЧЕР =====================

struct LauncherApp {
    rt: Arc<Mutex<Runtime>>,
    rx: Receiver<TrayCmd>,
    // Окно логов: None — закрыто, Some(строки) — открыто
    logs: Option<Vec<String>>,
    logs_scroll_to_end: bool,
    // --tray: скрыть окно на первом кадре (до этого viewport ещё не существует)
    hide_on_start: bool,
    tray: Option<tray::TrayHandle>,
    tray_status: Option<ServerStatus>,
}

impl eframe::App for LauncherApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // --tray: спрятать окно, когда оно уже создано (первый кадр)
        if self.hide_on_start {
            self.hide_on_start = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            self.rt.lock().unwrap().minimized_to_tray = true;
        }

        ctx.request_repaint_after(Duration::from_millis(300));

        // Трей попросил показать окно (в т.ч. когда приложение свёрнуто)
        {
            let mut rt = self.rt.lock().unwrap();
            if rt.show_requested {
                rt.show_requested = false;
                rt.minimized_to_tray = false;
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            }
        }

        // Только Show требует команд окна; остальное обрабатывает фоновый
        // поток (см. tray_worker ниже), потому что когда окно скрыто в трей,
        // egui почти не перерисовывается и этот цикл не успевает за меню.
        while let Ok(cmd) = self.rx.try_recv() {
            if let TrayCmd::Show = cmd {
                self.rt.lock().unwrap().minimized_to_tray = false;
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            }
        }

        let (status, update) = {
            let rt = self.rt.lock().unwrap();
            (rt.status, rt.update.clone())
        };

        // Иконка/текст трея следуют за статусом сервера.
        if self.tray_status != Some(status) {
            self.tray_status = Some(status);
            if let Some(h) = &self.tray {
                let (color, label, tip) = match status {
                    ServerStatus::Running => ([0x1D, 0xB9, 0x54, 255], "Радио работает в фоне", "ETS2 Radio DJ — работает"),
                    ServerStatus::Starting => ([0xF2, 0xC1, 0x4B, 255], "Радио запускается…", "ETS2 Radio DJ — запускается"),
                    ServerStatus::Failed => ([0xE5, 0x48, 0x48, 255], "Сервер не запустился", "ETS2 Radio DJ — ошибка, смотри server.log"),
                    ServerStatus::Checking => ([0x9A, 0xA0, 0xA8, 255], "Проверяю радио…", "ETS2 Radio DJ"),
                };
                h.status_item.set_text(label);
                let _ = h.icon.set_icon(Some(tray::status_icon(color)));
                let _ = h.icon.set_tooltip(Some(tip));
            }
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG))
            .show(ctx, |ui| {
                egui::Frame::none().inner_margin(egui::Margin::symmetric(18.0, 16.0)).show(ui, |ui| {
                    header(ui, "Сервер в фоне · окно можно закрыть");
                    ui.add_space(18.0);

                    // Статус
                    let (color, label, sub) = match status {
                        ServerStatus::Running => (GREEN, "Радио работает", "http://127.0.0.1:5000"),
                        ServerStatus::Starting => (YELLOW, "Запускаю…", "pythonw поднимается"),
                        ServerStatus::Failed => (RED, "Сервер не запустился", "смотри server.log в AppData"),
                        ServerStatus::Checking => (DIM, "Проверяю…", ""),
                    };
                    egui::Frame::none()
                        .fill(SURFACE)
                        .rounding(12.0)
                        .stroke(egui::Stroke::new(1.0, HAIRLINE))
                        .inner_margin(egui::Margin::symmetric(16.0, 14.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let (r, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
                                ui.painter().circle_filled(r.center(), 5.5, color);
                                ui.add_space(4.0);
                                ui.label(egui::RichText::new(label).size(15.0).strong().color(color));
                            });
                            if !sub.is_empty() {
                                ui.add_space(2.0);
                                ui.label(egui::RichText::new(sub).size(11.0).color(DIM).monospace());
                            }
                        });

                    ui.add_space(12.0);
                    if ui.add_enabled(status == ServerStatus::Running, primary_button("Открыть панель", ui.available_width(), status == ServerStatus::Running)).clicked() {
                        proc::open_url("http://127.0.0.1:5000");
                    }
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        let w = (ui.available_width() - 6.0) / 2.0;
                        if ui.add(ghost_button("Перезапустить", w, true)).clicked() {
                            proc::kill_server();
                        }
                        if ui.add(ghost_button("Папка установки", w, true)).clicked() {
                            proc::open_folder(&local_app_dir());
                        }
                    });

                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        let w = (ui.available_width() - 6.0) / 2.0;
                        if ui.add(ghost_button("Логи", w, true)).clicked() {
                            self.logs = Some(proc::tail_log(&local_app_dir(), 400));
                            self.logs_scroll_to_end = true;
                        }
                        if ui.add(ghost_button("Закрыть", w, true)).clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                            self.rt.lock().unwrap().minimized_to_tray = true;
                        }
                    });

                    if let Some(tag) = update {
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(format!("Доступно обновление {tag}")).size(11.5).color(YELLOW));
                            if ui.add(ghost_button("Открыть", 90.0, true)).clicked() {
                                proc::open_url("https://github.com/bmarcnhii-max/ets2-radio-dj/releases/latest");
                            }
                        });
                    }

                    ui.add_space(10.0);
                    ui.label(egui::RichText::new(
                        "Закрой окно — радио продолжит работать в фоне. Иконка в трее: статус, открыть, перезапуск, выход.",
                    ).size(10.5).color(DIM));
                });
            });

        // ---- Окно логов ----
        if let Some(lines) = self.logs.clone() {
            let mut open = true;
            egui::Window::new("Логи сервера")
                .open(&mut open)
                .resizable(true)
                .default_size([640.0_f32, 420.0])
                .frame(egui::Frame::window(&ctx.style()).fill(BG).stroke(egui::Stroke::new(1.0, HAIRLINE)))
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        if ui.add(ghost_button("Обновить", 96.0, true)).clicked() {
                            self.logs = Some(proc::tail_log(&local_app_dir(), 400));
                            self.logs_scroll_to_end = true;
                        }
                        if ui.add(ghost_button("Копировать", 110.0, true)).clicked() {
                            ui.output_mut(|o| o.copied_text = lines.join("\n"));
                        }
                        if ui.add(ghost_button("Строка", 90.0, true)).clicked() {
                            // подсветим ошибки в тексте ниже — кнопка для поиска
                        }
                    });
                    ui.add_space(6.0);
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .stick_to_bottom(self.logs_scroll_to_end)
                        .show(ui, |ui| {
                            for line in &lines {
                                let low = line.to_lowercase();
                                let color = if low.contains("error") || low.contains("traceback") {
                                    RED
                                } else if low.contains("warn") {
                                    YELLOW
                                } else if low.contains("[ok]") {
                                    GREEN
                                } else {
                                    MUTED
                                };
                                ui.label(egui::RichText::new(line).monospace().size(11.0).color(color));
                            }
                        });
                    self.logs_scroll_to_end = false;
                });
            if !open {
                self.logs = None;
            }
        }

        // Закрытие окна = свернуть в трей, а не выход
        let close = ctx.input(|i| i.viewport().close_requested());
        if close {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            self.rt.lock().unwrap().minimized_to_tray = true;
        }
    }
}

// ===================== ФОНОВЫЙ ОБРАБОТЧИК ТРЕЯ =====================
// Отдельный поток: меню трея работает, даже когда окно скрыто.
// Show отдаём в UI через канал надзора (флаг в Runtime), остальное делаем здесь.
fn tray_worker(app_dir: PathBuf, rt: Arc<Mutex<Runtime>>) {
    loop {
        std::thread::sleep(Duration::from_millis(200));
        // канал трея опрашивается через глобальный обработчик → очередь в tray.rs
        if let Some(cmd) = tray::take_command() {
            match cmd {
                TrayCmd::Show => {
                    rt.lock().unwrap().show_requested = true;
                }
                TrayCmd::OpenPanel => proc::open_url("http://127.0.0.1:5000"),
                TrayCmd::Restart => {
                    proc::restart_server(&app_dir);
                }
                TrayCmd::ToggleAutostart => {
                    if proc::autostart_enabled() {
                        proc::disable_autostart();
                    } else {
                        let _ = proc::enable_autostart(&app_dir);
                    }
                }
                TrayCmd::Quit => {
                    proc::shutdown_server();
                    std::process::exit(0);
                }
            }
        }
    }
}

// ===================== ТОЧКА ВХОДА =====================

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let force_install = args.iter().any(|a| a == "--install");
    let auto_start = args.iter().any(|a| a == "--auto");
    let app_dir = local_app_dir();
    let installed = app_dir.join("server.py").exists();

    if force_install || !installed {
        let state = Arc::new(Mutex::new(InstallState::new()));
        let options = eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_title("ETS2 Radio DJ — установка")
                .with_inner_size([560.0_f32, 560.0])
                .with_min_inner_size([480.0_f32, 460.0])
                .with_resizable(true),
            ..Default::default()
        };
        return eframe::run_native("ETS2 Radio DJ", options, Box::new(move |cc| {
            apply_style(&cc.egui_ctx);
            Box::new(InstallerApp { state, auto_start, started: false })
        }));
    }

    // Второй экземпляр: не деремся за порт/сервер, а открываем панель и выходим.
    // Иначе два супервизора по очереди глушат чужой server.py — «сама перезапускается».
    let _single = match proc::try_acquire_single_instance() {
        Some(g) => g,
        None => {
            proc::open_url("http://127.0.0.1:5000");
            return Ok(());
        }
    };

    // Лаунчер: канал трея создаём ДО трея
    let (tx, rx) = channel();
    tray::init_channel(tx);
    let rt = Arc::new(Mutex::new(Runtime {
        status: ServerStatus::Checking,
        update: None,
        minimized_to_tray: false,
        show_requested: false,
    }));
    {
        let rt = rt.clone();
        let d = app_dir.clone();
        std::thread::spawn(move || supervisor(rt, d));
    }
    {
        let rt = rt.clone();
        std::thread::spawn(move || update_check(rt));
    }
    {
        // Обработчик меню трея не зависит от перерисовки окна
        let rt = rt.clone();
        let d = app_dir.clone();
        std::thread::spawn(move || tray_worker(d, rt));
    }
    let tray_handle = tray::build(app_dir.clone(), proc::autostart_enabled());
    // Трей живёт всё время работы лаунчера; статус в меню обновляет поток ниже.
    if let Ok(h) = tray_handle.as_ref() {
        h.status_item.set_text("Радио работает в фоне");
        let _ = h.icon.set_tooltip(Some("ETS2 Radio DJ — работает"));
        let _ = h.icon.set_icon(Some(tray::status_icon([0x1D, 0xB9, 0x54, 255])));
    }

    let start_hidden = std::env::args().any(|a| a == "--tray");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("ETS2 Radio DJ")
            .with_inner_size([420.0_f32, 380.0])
            .with_min_inner_size([380.0_f32, 340.0])
            .with_resizable(false)
            // при автозапуске окно вообще не создаётся видимым
            .with_visible(!start_hidden),
        ..Default::default()
    };
    eframe::run_native("ETS2 Radio DJ", options, Box::new(move |cc| {
        apply_style(&cc.egui_ctx);
        let start_hidden = std::env::args().any(|a| a == "--tray");
        Box::new(LauncherApp {
            rt: rt.clone(),
            rx,
            logs: None,
            logs_scroll_to_end: false,
            hide_on_start: start_hidden,
            tray: tray_handle.ok(),
            tray_status: None,
        })
    }))
}
