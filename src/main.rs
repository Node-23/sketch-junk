#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use eframe::egui;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::time::{Duration, Instant};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

const DEFAULT_VRAY: &str = r"C:\Program Files\Chaos\V-Ray\V-Ray for SketchUp\extension\vrayappsdk\bin\vray.exe";
const MAX_LOG_LINES: usize = 3000;
const VERSION: &str = env!("CARGO_PKG_VERSION");
const REPO: &str = "Node-23/sketch-junk";
const INSTALLER_ASSET: &str = "Instalador-VRayFila.exe";

// ---------- atualização automática (GitHub Releases) ----------

#[derive(Clone)]
struct UpdateInfo {
    version: String,
    url: String,
}

#[derive(Clone)]
enum UpdateState {
    Idle,
    Checking,
    UpToDate,
    Available(UpdateInfo),
    Downloading,
    Error(String),
}

/// "v1.2.3" -> (1, 2, 3); partes que faltam valem 0.
fn parse_version(v: &str) -> Option<(u32, u32, u32)> {
    let mut it = v.trim().trim_start_matches('v').split('.');
    let mut next = || -> Option<u32> {
        match it.next() {
            Some(p) => p.split(['-', '+']).next()?.parse().ok(),
            None => Some(0),
        }
    };
    Some((next()?, next()?, next()?))
}

fn is_newer(remote: &str, local: &str) -> bool {
    match (parse_version(remote), parse_version(local)) {
        (Some(r), Some(l)) => r > l,
        _ => false,
    }
}

fn http_agent(secs: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(secs)))
        .build()
        .into()
}

fn fetch_latest() -> Result<Option<UpdateInfo>, String> {
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let mut resp = match http_agent(15)
        .get(&url)
        .header("User-Agent", format!("vray-fila/{VERSION}"))
        .header("Accept", "application/vnd.github+json")
        .call()
    {
        Ok(r) => r,
        Err(ureq::Error::StatusCode(404)) => return Ok(None), // ainda sem releases
        Err(e) => return Err(format!("não foi possível consultar o GitHub: {e}")),
    };
    let body = resp.body_mut().read_to_string().map_err(|e| e.to_string())?;
    let json: serde_json::Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    let tag = json["tag_name"].as_str().ok_or("release sem tag_name")?;
    if !is_newer(tag, VERSION) {
        return Ok(None);
    }
    let asset_url = json["assets"]
        .as_array()
        .and_then(|a| a.iter().find(|x| x["name"].as_str() == Some(INSTALLER_ASSET)))
        .and_then(|x| x["browser_download_url"].as_str())
        .ok_or_else(|| format!("a release {tag} não tem o arquivo {INSTALLER_ASSET}"))?;
    Ok(Some(UpdateInfo {
        version: tag.trim_start_matches('v').to_string(),
        url: asset_url.to_string(),
    }))
}

fn check_for_update(state: Arc<Mutex<UpdateState>>, ctx: egui::Context) {
    *state.lock().unwrap() = UpdateState::Checking;
    std::thread::spawn(move || {
        let result = match fetch_latest() {
            Ok(Some(info)) => UpdateState::Available(info),
            Ok(None) => UpdateState::UpToDate,
            Err(e) => UpdateState::Error(e),
        };
        *state.lock().unwrap() = result;
        ctx.request_repaint();
    });
}

/// Baixa o instalador, executa em modo silencioso e encerra o programa.
fn download_and_install(info: UpdateInfo, state: Arc<Mutex<UpdateState>>, ctx: egui::Context) {
    *state.lock().unwrap() = UpdateState::Downloading;
    std::thread::spawn(move || {
        let run = || -> Result<(), String> {
            let dir = std::env::temp_dir().join("VRayFila-update");
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let file = dir.join(INSTALLER_ASSET);
            let resp = http_agent(300)
                .get(&info.url)
                .header("User-Agent", format!("vray-fila/{VERSION}"))
                .call()
                .map_err(|e| format!("falha ao baixar: {e}"))?;
            let mut out = std::fs::File::create(&file).map_err(|e| e.to_string())?;
            let n = std::io::copy(&mut resp.into_body().into_reader(), &mut out)
                .map_err(|e| format!("falha ao baixar: {e}"))?;
            drop(out);
            if n < 100_000 {
                return Err(format!("download incompleto ({n} bytes)"));
            }
            let mut cmd = Command::new(&file);
            cmd.arg("/S");
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(0x0800_0000 | 0x0000_0008); // sem janela + destacado
            }
            cmd.spawn().map_err(|e| format!("falha ao executar o instalador: {e}"))?;
            Ok(())
        };
        match run() {
            // o instalador espera o programa fechar para trocar o .exe
            Ok(()) => std::process::exit(0),
            Err(e) => {
                *state.lock().unwrap() = UpdateState::Error(e);
                ctx.request_repaint();
            }
        }
    });
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
enum Format {
    Exr,
    Vrimg,
    Png,
    Tiff,
    Tif,
}

impl Format {
    const ALL: [Format; 5] = [Format::Exr, Format::Vrimg, Format::Png, Format::Tiff, Format::Tif];
    fn ext(self) -> &'static str {
        match self {
            Format::Exr => "exr",
            Format::Vrimg => "vrimg",
            Format::Png => "png",
            Format::Tiff => "tiff",
            Format::Tif => "tif",
        }
    }
    fn label(self) -> &'static str {
        match self {
            Format::Exr => "EXR (.exr)",
            Format::Vrimg => "V-Ray image (.vrimg)",
            Format::Png => "PNG (.png)",
            Format::Tiff => "TIFF (.tiff)",
            Format::Tif => "TIFF (.tif)",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
enum Engine {
    FromScene,
    Cpu,
    Cuda,
    Rtx,
}

impl Engine {
    const ALL: [Engine; 4] = [Engine::FromScene, Engine::Cpu, Engine::Cuda, Engine::Rtx];
    fn label(self) -> &'static str {
        match self {
            Engine::FromScene => "O que está no .vrscene",
            Engine::Cpu => "CPU",
            Engine::Cuda => "GPU (CUDA)",
            Engine::Rtx => "GPU (RTX)",
        }
    }
    fn arg(self) -> Option<&'static str> {
        match self {
            Engine::FromScene => None,
            Engine::Cpu => Some("-rtEngine=0"),
            Engine::Cuda => Some("-rtEngine=5"),
            Engine::Rtx => Some("-rtEngine=7"),
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Config {
    vray_exe: String,
    scenes_dir: String,
    out_dir: String,
    format: Format,
    engine: Engine,
    extra_args: String,
    skip_existing: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            vray_exe: DEFAULT_VRAY.to_string(),
            scenes_dir: String::new(),
            out_dir: String::new(),
            format: Format::Exr,
            engine: Engine::FromScene,
            extra_args: String::new(),
            skip_existing: false,
        }
    }
}

fn config_path() -> PathBuf {
    let exe = std::env::current_exe().unwrap_or_default();
    exe.parent().unwrap_or(Path::new(".")).join("vray-fila.json")
}

fn load_config() -> Config {
    std::fs::read_to_string(config_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

#[derive(Clone, Copy, PartialEq)]
enum Status {
    Pending,
    Running,
    Done,
    Failed,
    Skipped,
    Cancelled,
}

impl Status {
    fn text(self) -> &'static str {
        match self {
            Status::Pending => "na fila",
            Status::Running => "renderizando...",
            Status::Done => "concluída",
            Status::Failed => "falhou",
            Status::Skipped => "pulada (já existe)",
            Status::Cancelled => "cancelada",
        }
    }
    fn color(self) -> egui::Color32 {
        match self {
            Status::Pending => egui::Color32::GRAY,
            Status::Running => egui::Color32::from_rgb(230, 180, 60),
            Status::Done => egui::Color32::from_rgb(90, 190, 110),
            Status::Failed => egui::Color32::from_rgb(220, 90, 90),
            Status::Skipped | Status::Cancelled => egui::Color32::LIGHT_GRAY,
        }
    }
}

#[derive(Default)]
struct Shared {
    statuses: Vec<Status>,
    log: Vec<String>,
    running: bool,
    /// progresso (0.0..=1.0) da cena que está renderizando
    current_frac: f32,
    /// tempo gasto em cada cena (mesma ordem de `statuses`)
    durations: Vec<Duration>,
    /// tempo total da fila, preenchido quando ela termina
    total: Option<Duration>,
    /// arquivo de log da execução atual (sem limite de linhas)
    file: Option<std::fs::File>,
}

impl Shared {
    fn push_log(&mut self, line: String) {
        if let Some(f) = self.file.as_mut() {
            let ts = chrono::Local::now().format("%H:%M:%S");
            let _ = writeln!(f, "[{ts}] {line}");
        }
        self.log.push(line);
        if self.log.len() > MAX_LOG_LINES {
            let extra = self.log.len() - MAX_LOG_LINES;
            self.log.drain(..extra);
        }
    }
}

struct App {
    cfg: Config,
    scenes: Vec<PathBuf>,
    selected: Option<usize>,
    shared: Arc<Mutex<Shared>>,
    child: Arc<Mutex<Option<Child>>>,
    stop: Arc<AtomicBool>,
    last_saved: String,
    log_path: Option<PathBuf>,
    update: Arc<Mutex<UpdateState>>,
    update_dismissed: bool,
}

impl App {
    fn new(ctx: egui::Context) -> Self {
        let update = Arc::new(Mutex::new(UpdateState::Idle));
        check_for_update(update.clone(), ctx);
        App {
            cfg: load_config(),
            scenes: Vec::new(),
            selected: None,
            shared: Arc::new(Mutex::new(Shared::default())),
            child: Arc::new(Mutex::new(None)),
            stop: Arc::new(AtomicBool::new(false)),
            last_saved: String::new(),
            log_path: None,
            update,
            update_dismissed: false,
        }
    }

    /// Salva só quando algo mudou (chamado a cada frame).
    fn save_config(&mut self) {
        if let Ok(s) = serde_json::to_string_pretty(&self.cfg) {
            if s != self.last_saved {
                if std::fs::write(config_path(), &s).is_ok() {
                    self.last_saved = s;
                }
            }
        }
    }

    fn is_running(&self) -> bool {
        self.shared.lock().unwrap().running
    }

    fn start(&mut self, ctx: &egui::Context) {
        self.save_config();
        {
            let mut sh = self.shared.lock().unwrap();
            sh.running = true;
            sh.statuses = vec![Status::Pending; self.scenes.len()];
            sh.durations = vec![Duration::ZERO; self.scenes.len()];
            sh.total = None;
            sh.log.clear();
            sh.file = None;
        }
        let logs_dir = Path::new(&self.cfg.out_dir).join("logs");
        let log_file = logs_dir.join(format!(
            "fila-{}.log",
            chrono::Local::now().format("%Y-%m-%d_%H-%M-%S")
        ));
        let opened = std::fs::create_dir_all(&logs_dir)
            .and_then(|_| std::fs::File::create(&log_file));
        {
            let mut sh = self.shared.lock().unwrap();
            match opened {
                Ok(f) => {
                    sh.file = Some(f);
                    sh.push_log(format!("Log salvo em {}", log_file.display()));
                }
                Err(e) => sh.push_log(format!(
                    "!! Não foi possível criar o arquivo de log em {}: {e}",
                    logs_dir.display()
                )),
            }
            sh.push_log(format!("V-Ray: {}", self.cfg.vray_exe));
            sh.push_log(format!(
                "Formato: {} | Motor: {} | Extras: {} | Pular existentes: {}",
                self.cfg.format.label(),
                self.cfg.engine.label(),
                self.cfg.extra_args,
                self.cfg.skip_existing
            ));
            sh.push_log(format!("{} cena(s) na fila", self.scenes.len()));
        }
        self.log_path = Some(logs_dir);
        self.stop.store(false, Ordering::SeqCst);

        let scenes = self.scenes.clone();
        let vray = self.cfg.vray_exe.clone();
        let out_dir = PathBuf::from(&self.cfg.out_dir);
        let format = self.cfg.format;
        let engine = self.cfg.engine;
        let extra: Vec<String> = split_args(&self.cfg.extra_args);
        let skip = self.cfg.skip_existing;
        let shared = self.shared.clone();
        let child_slot = self.child.clone();
        let stop = self.stop.clone();
        let ctx = ctx.clone();

        std::thread::spawn(move || {
            let log = |line: String| {
                shared.lock().unwrap().push_log(line);
                ctx.request_repaint();
            };
            let set = |i: usize, s: Status| {
                shared.lock().unwrap().statuses[i] = s;
                ctx.request_repaint();
            };

            let queue_start = Instant::now();
            let mut results: Vec<(String, Status, Duration)> = Vec::new();

            for (i, scene) in scenes.iter().enumerate() {
                let stem = scene.file_stem().and_then(|s| s.to_str()).unwrap_or("cena");
                if stop.load(Ordering::SeqCst) {
                    set(i, Status::Cancelled);
                    results.push((stem.to_string(), Status::Cancelled, Duration::ZERO));
                    continue;
                }
                let img = out_dir.join(format!("{stem}.{}", format.ext()));

                if skip && img.exists() {
                    log(format!("== {stem}: já existe, pulando"));
                    set(i, Status::Skipped);
                    results.push((stem.to_string(), Status::Skipped, Duration::ZERO));
                    continue;
                }

                let scene_start = Instant::now();
                set(i, Status::Running);
                shared.lock().unwrap().current_frac = 0.0;
                log(format!("== [{}/{}] {stem}", i + 1, scenes.len()));

                let mut cmd = Command::new(&vray);
                cmd.arg(format!("-sceneFile={}", scene.display()))
                    .arg(format!("-imgFile={}", img.display()))
                    .arg("-display=0")
                    .arg("-autoClose=1");
                if let Some(a) = engine.arg() {
                    cmd.arg(a);
                }
                cmd.args(&extra)
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped());
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
                }

                let mut child = match cmd.spawn() {
                    Ok(c) => c,
                    Err(e) => {
                        log(format!("Erro ao iniciar o V-Ray ({vray}): {e}"));
                        set(i, Status::Failed);
                        results.push((stem.to_string(), Status::Failed, scene_start.elapsed()));
                        continue;
                    }
                };
                let stdout = child.stdout.take();
                let stderr = child.stderr.take();
                *child_slot.lock().unwrap() = Some(child);

                let mut readers = Vec::new();
                for stream in [
                    stdout.map(|s| Box::new(s) as Box<dyn Read + Send>),
                    stderr.map(|s| Box::new(s) as Box<dyn Read + Send>),
                ]
                .into_iter()
                .flatten()
                {
                    let shared = shared.clone();
                    let ctx = ctx.clone();
                    readers.push(std::thread::spawn(move || {
                        read_lines(stream, |line| {
                            let mut sh = shared.lock().unwrap();
                            if let Some(p) = parse_percent(&line) {
                                sh.current_frac = p.max(sh.current_frac);
                            }
                            sh.push_log(line);
                            drop(sh);
                            ctx.request_repaint();
                        });
                    }));
                }
                for r in readers {
                    let _ = r.join();
                }

                let code = child_slot
                    .lock()
                    .unwrap()
                    .take()
                    .and_then(|mut c| c.wait().ok());
                let ok = code.map(|c| c.success()).unwrap_or(false);
                shared.lock().unwrap().current_frac = 0.0;
                let elapsed = scene_start.elapsed();
                let final_status = if stop.load(Ordering::SeqCst) {
                    Status::Cancelled
                } else if ok && img_written(&out_dir, stem) {
                    Status::Done
                } else {
                    log(format!("!! {stem}: o V-Ray terminou com erro ou não gerou imagem"));
                    Status::Failed
                };
                log(format!("== {stem}: {} em {}", final_status.text(), fmt_dur(elapsed)));
                shared.lock().unwrap().durations[i] = elapsed;
                set(i, final_status);
                results.push((stem.to_string(), final_status, elapsed));
            }

            log("==== RESUMO ====".to_string());
            for (name, st, d) in &results {
                log(format!("{name}: {} ({})", st.text(), fmt_dur(*d)));
            }
            let count = |s: Status| results.iter().filter(|r| r.1 == s).count();
            log(format!(
                "{} concluída(s), {} falha(s), {} pulada(s), {} cancelada(s) — tempo total {}",
                count(Status::Done),
                count(Status::Failed),
                count(Status::Skipped),
                count(Status::Cancelled),
                fmt_dur(queue_start.elapsed())
            ));

            let mut sh = shared.lock().unwrap();
            sh.running = false;
            sh.total = Some(queue_start.elapsed());
            sh.push_log("== Fila finalizada".to_string());
            sh.file = None;
            ctx.request_repaint();
        });
    }

    fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(c) = self.child.lock().unwrap().as_mut() {
            let _ = c.kill();
        }
    }
}

/// Com render elements separados, o V-Ray pode gerar `cena.Elemento.exr`;
/// basta existir algum arquivo que comece com o nome da cena.
fn img_written(dir: &Path, stem: &str) -> bool {
    std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .any(|e| e.file_name().to_string_lossy().starts_with(stem))
        })
        .unwrap_or(false)
}

/// Lê um stream dividindo em linhas por \n ou \r (o V-Ray usa \r no progresso).
fn read_lines(mut r: impl Read, mut on_line: impl FnMut(String)) {
    let mut buf = [0u8; 4096];
    let mut line: Vec<u8> = Vec::new();
    loop {
        match r.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                for &b in &buf[..n] {
                    if b == b'\n' || b == b'\r' {
                        if !line.is_empty() {
                            on_line(String::from_utf8_lossy(&line).into_owned());
                            line.clear();
                        }
                    } else {
                        line.push(b);
                    }
                }
            }
        }
    }
    if !line.is_empty() {
        on_line(String::from_utf8_lossy(&line).into_owned());
    }
}

fn open_folder(dir: &Path) {
    #[cfg(windows)]
    let opener = "explorer";
    #[cfg(not(windows))]
    let opener = "xdg-open";
    let _ = Command::new(opener).arg(dir).spawn();
}

fn fmt_dur(d: Duration) -> String {
    let t = d.as_secs();
    format!("{:02}:{:02}:{:02}", t / 3600, (t % 3600) / 60, t % 60)
}

/// Extrai o progresso (0.0..=1.0) de linhas de log do V-Ray como
/// "Rendering image: 45.3%". Só considera linhas que falam de render.
fn parse_percent(line: &str) -> Option<f32> {
    if !line.to_lowercase().contains("render") {
        return None;
    }
    let idx = line.rfind('%')?;
    let digits: String = line[..idx]
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == ',')
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    let v: f32 = digits.replace(',', ".").parse().ok()?;
    (0.0..=100.0).contains(&v).then_some(v / 100.0)
}

/// Divide argumentos respeitando aspas duplas.
fn split_args(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_q = false;
    for ch in s.chars() {
        match ch {
            '"' => in_q = !in_q,
            c if c.is_whitespace() && !in_q => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let running = self.is_running();
        let (statuses, log, frac, durations, total_time) = {
            let sh = self.shared.lock().unwrap();
            (
                sh.statuses.clone(),
                sh.log.clone(),
                sh.current_frac,
                sh.durations.clone(),
                sh.total,
            )
        };
        self.save_config();

        egui::Panel::bottom("log")
            .resizable(true)
            .default_size(220.0)
            .show(ui, |ui| {
                ui.label("Log do V-Ray");
                egui::ScrollArea::vertical()
                    .stick_to_bottom(true)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for l in &log {
                            ui.label(egui::RichText::new(l).monospace().size(12.0));
                        }
                    });
            });

        let update_state = self.update.lock().unwrap().clone();
        egui::CentralPanel::default().show(ui, |ui| {
            match &update_state {
                UpdateState::Available(info) if !self.update_dismissed => {
                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(format!(
                                "🔔 Nova versão {} disponível (você tem {VERSION})",
                                info.version
                            ));
                            if ui
                                .add_enabled(!running, egui::Button::new("Atualizar agora"))
                                .on_disabled_hover_text("Termine ou pare a fila antes de atualizar")
                                .clicked()
                            {
                                download_and_install(info.clone(), self.update.clone(), ctx.clone());
                            }
                            if ui.button("Depois").clicked() {
                                self.update_dismissed = true;
                            }
                        });
                    });
                }
                UpdateState::Downloading => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Baixando a atualização… o programa vai fechar e reabrir sozinho.");
                    });
                }
                UpdateState::Error(e) => {
                    ui.colored_label(
                        egui::Color32::from_rgb(220, 90, 90),
                        format!("Atualização: {e}"),
                    );
                }
                _ => {}
            }
            ui.add_enabled_ui(!running, |ui| {
                egui::Grid::new("cfg").num_columns(3).spacing([8.0, 6.0]).show(ui, |ui| {
                    ui.label("vray.exe");
                    ui.add(egui::TextEdit::singleline(&mut self.cfg.vray_exe).desired_width(480.0));
                    if ui.button("Procurar…").clicked() {
                        let mut dlg = rfd::FileDialog::new().add_filter("vray.exe", &["exe"]);
                        if let Some(dir) = Path::new(&self.cfg.vray_exe).parent() {
                            dlg = dlg.set_directory(dir);
                        }
                        if let Some(p) = dlg.pick_file() {
                            self.cfg.vray_exe = p.display().to_string();
                        }
                    }
                    ui.end_row();

                    ui.label("Pasta de saída");
                    ui.add(egui::TextEdit::singleline(&mut self.cfg.out_dir).desired_width(480.0));
                    if ui.button("Escolher…").clicked() {
                        let mut dlg = rfd::FileDialog::new();
                        if !self.cfg.out_dir.is_empty() {
                            dlg = dlg.set_directory(&self.cfg.out_dir);
                        }
                        if let Some(p) = dlg.pick_folder() {
                            self.cfg.out_dir = p.display().to_string();
                        }
                    }
                    ui.end_row();

                    ui.label("Formato");
                    egui::ComboBox::from_id_salt("fmt")
                        .selected_text(self.cfg.format.label())
                        .show_ui(ui, |ui| {
                            for f in Format::ALL {
                                ui.selectable_value(&mut self.cfg.format, f, f.label());
                            }
                        });
                    ui.end_row();

                    ui.label("Motor");
                    egui::ComboBox::from_id_salt("eng")
                        .selected_text(self.cfg.engine.label())
                        .show_ui(ui, |ui| {
                            for e in Engine::ALL {
                                ui.selectable_value(&mut self.cfg.engine, e, e.label());
                            }
                        });
                    ui.end_row();

                    ui.label("Argumentos extras");
                    ui.add(egui::TextEdit::singleline(&mut self.cfg.extra_args).desired_width(480.0));
                    ui.end_row();
                });
                ui.checkbox(&mut self.cfg.skip_existing, "Pular cenas cuja imagem já existe na pasta de saída");

                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("Adicionar cenas (.vrscene)…").clicked() {
                        let mut dlg = rfd::FileDialog::new().add_filter("V-Ray scene", &["vrscene"]);
                        if !self.cfg.scenes_dir.is_empty() {
                            dlg = dlg.set_directory(&self.cfg.scenes_dir);
                        }
                        if let Some(files) = dlg.pick_files() {
                            if let Some(dir) = files.first().and_then(|f| f.parent()) {
                                self.cfg.scenes_dir = dir.display().to_string();
                            }
                            for f in files {
                                if !self.scenes.contains(&f) {
                                    self.scenes.push(f);
                                }
                            }
                        }
                    }
                    if ui
                        .add_enabled(self.selected.is_some(), egui::Button::new("Remover"))
                        .clicked()
                    {
                        if let Some(i) = self.selected.take() {
                            if i < self.scenes.len() {
                                self.scenes.remove(i);
                            }
                        }
                    }
                    if ui.button("Limpar").clicked() {
                        self.scenes.clear();
                        self.selected = None;
                    }
                    if ui
                        .add_enabled(self.selected.map_or(false, |i| i > 0), egui::Button::new("▲"))
                        .clicked()
                    {
                        if let Some(i) = self.selected {
                            self.scenes.swap(i, i - 1);
                            self.selected = Some(i - 1);
                        }
                    }
                    if ui
                        .add_enabled(
                            self.selected.map_or(false, |i| i + 1 < self.scenes.len()),
                            egui::Button::new("▼"),
                        )
                        .clicked()
                    {
                        if let Some(i) = self.selected {
                            self.scenes.swap(i, i + 1);
                            self.selected = Some(i + 1);
                        }
                    }
                });
            });

            ui.horizontal(|ui| {
                let ready = !self.scenes.is_empty()
                    && !self.cfg.out_dir.trim().is_empty()
                    && !self.cfg.vray_exe.trim().is_empty();
                if running {
                    if ui.button("⏹ Parar").clicked() {
                        self.stop();
                    }
                    ui.spinner();
                } else if ui
                    .add_enabled(ready, egui::Button::new("▶ Iniciar fila"))
                    .clicked()
                {
                    self.start(&ctx);
                }
                ui.label(format!("{} cena(s) na fila", self.scenes.len()));
                let dir = Path::new(&self.cfg.out_dir).join("logs");
                if ui
                    .add_enabled(dir.is_dir(), egui::Button::new("📂 Abrir pasta de logs"))
                    .clicked()
                {
                    open_folder(&dir);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let checking = matches!(update_state, UpdateState::Checking);
                    if ui
                        .add_enabled(!checking && !running, egui::Button::new("Buscar atualizações"))
                        .clicked()
                    {
                        self.update_dismissed = false;
                        check_for_update(self.update.clone(), ctx.clone());
                    }
                    let status = match &update_state {
                        UpdateState::Checking => " · verificando…",
                        UpdateState::UpToDate => " · atualizado",
                        _ => "",
                    };
                    ui.weak(format!("v{VERSION}{status}"));
                });
            });
            if !statuses.is_empty() {
                let total = statuses.len();
                let finished = statuses
                    .iter()
                    .filter(|s| !matches!(s, Status::Pending | Status::Running))
                    .count();
                let current = if running { frac.clamp(0.0, 1.0) } else { 0.0 };
                let overall = ((finished as f32 + current) / total as f32).clamp(0.0, 1.0);
                ui.add(
                    egui::ProgressBar::new(overall)
                        .text(format!(
                            "{:.0}%  ({} de {} cenas concluídas)",
                            overall * 100.0,
                            finished,
                            total
                        ))
                        .desired_height(22.0),
                );
                if let (false, Some(t)) = (running, total_time) {
                    ui.label(
                        egui::RichText::new(format!("⏱ Tempo total de render: {}", fmt_dur(t)))
                            .strong(),
                    );
                }
            }
            ui.separator();

            egui::ScrollArea::vertical().id_salt("scenes").show(ui, |ui| {
                for (i, scene) in self.scenes.iter().enumerate() {
                    let name = scene
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("?");
                    ui.horizontal(|ui| {
                        let sel = self.selected == Some(i);
                        if ui
                            .add_enabled(!running, egui::Button::selectable(sel, name))
                            .clicked()
                        {
                            self.selected = Some(i);
                        }
                        if let Some(&st) = statuses.get(i) {
                            let mut text = st.text().to_string();
                            if st == Status::Running && frac > 0.0 {
                                text = format!("{text} {:.0}%", frac.clamp(0.0, 1.0) * 100.0);
                            }
                            if let Some(&d) = durations.get(i) {
                                if d > Duration::ZERO && st != Status::Running {
                                    text = format!("{text} — {}", fmt_dur(d));
                                }
                            }
                            ui.colored_label(st.color(), text);
                        }
                    });
                }
            });
        });
    }

    fn on_exit(&mut self) {
        self.save_config();
        self.stop();
    }
}

fn main() -> eframe::Result {
    let mut viewport = egui::ViewportBuilder::default().with_inner_size([820.0, 700.0]);
    if let Ok(img) = image::load_from_memory(include_bytes!("../assets/icon-256.png")) {
        let img = img.to_rgba8();
        let (width, height) = img.dimensions();
        viewport = viewport.with_icon(egui::IconData {
            rgba: img.into_raw(),
            width,
            height,
        });
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        &format!("V-Ray Fila de Render v{VERSION}"),
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc.egui_ctx.clone())))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_parsing() {
        assert_eq!(parse_percent("Rendering image: 45.5%"), Some(0.455));
        assert_eq!(parse_percent("rendering 12,5% done"), Some(0.125));
        assert_eq!(parse_percent("Memory usage 80%"), None);
        assert_eq!(parse_percent("Rendering started"), None);
        assert_eq!(parse_percent("Rendering 250%"), None);
    }
}

#[cfg(test)]
mod update_tests {
    use super::*;

    #[test]
    fn version_compare() {
        assert!(is_newer("v0.2.0", "0.1.0"));
        assert!(is_newer("1.0.0", "0.9.9"));
        assert!(is_newer("v0.1.10", "0.1.9"));
        assert!(!is_newer("v0.1.0", "0.1.0"));
        assert!(!is_newer("v0.0.9", "0.1.0"));
        assert!(!is_newer("lixo", "0.1.0"));
        assert!(is_newer("v1.2", "1.1.9"));
    }
}

#[cfg(test)]
mod network_tests {
    /// Chama a API real do GitHub. Rode com: cargo test -- --ignored
    #[test]
    #[ignore]
    fn latest_release_lookup() {
        let r = super::fetch_latest();
        println!("{:?}", r.as_ref().map(|o| o.as_ref().map(|i| i.version.clone())));
        assert!(r.is_ok());
    }
}
