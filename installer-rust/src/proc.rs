// Процессные помощники: pythonw (без окна), порт 5000, планировщик, именованный мьютекс.
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;
pub const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

pub fn local_app_dir() -> PathBuf {
    let local = std::env::var("LOCALAPPDATA")
        .unwrap_or_else(|_| format!("{}/AppData/Local", std::env::var("USERPROFILE").unwrap_or_default()));
    PathBuf::from(local).join("ETS2RadioDJ")
}

pub fn hidden(program: &str, args: &[&str]) -> Command {
    let mut c = Command::new(program);
    c.args(args).creation_flags(CREATE_NO_WINDOW);
    c
}

pub fn run_hidden(program: &str, args: &[&str]) -> Result<i32, String> {
    hidden(program, args)
        .status()
        .map(|s| s.code().unwrap_or(-1))
        .map_err(|e| format!("{}: {}", program, e))
}

pub fn output_hidden(program: &str, args: &[&str]) -> Option<String> {
    hidden(program, args)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
}

/// pythonw.exe рядом с текущим python, иначе "py -3".
/// Возвращает (программа, префикс аргументов).
pub fn pythonw() -> Option<(String, Vec<String>)> {
    if let Some(py) = output_hidden("where", &["pythonw"]) {
        if let Some(first) = py.lines().next() {
            let p = first.trim().to_string();
            if !p.is_empty() {
                return Some((p, Vec::new()));
            }
        }
    }
    if output_hidden("where", &["py"]).is_some() {
        return Some(("py".into(), vec!["-3".into()]));
    }
    None
}

pub fn server_up() -> bool {
    std::net::TcpStream::connect_timeout(
        &"127.0.0.1:5000".parse().unwrap(),
        std::time::Duration::from_millis(250),
    )
    .is_ok()
}

/// Запуск сервера в фоне: pythonw, без окна, отвязан от родителя.
pub fn spawn_server(app_dir: &Path) -> Result<(), String> {
    if server_up() {
        return Ok(());
    }
    let (prog, mut args) = pythonw().ok_or("Python не найден (нужен python.org или Store)")?;
    args.push(app_dir.join("server.py").to_string_lossy().to_string());
    let argrefs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    let mut cmd = Command::new(&prog);
    cmd.args(&argrefs)
        .current_dir(app_dir)
        .env("RADIO_CACHE_DIR", app_dir.join("cache"))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP);
    // stdout/stderr в nul: pythonw их и так не открывает, но при "py -3" нужен
    // файл, иначе Python падает при print()
    if prog != "pythonw" {
        let log = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(app_dir.join("server.log"))
            .map_err(|e| format!("log: {}", e))?;
        cmd.stdout(log.try_clone().map_err(|e| e.to_string())?)
            .stderr(log);
    }
    cmd.spawn().map(|_| ()).map_err(|e| format!("{}: {}", prog, e))
}

pub fn kill_server() {
    // Порт 5000 держит наш сервер — гасим по PID, чтобы не попасть в чужой процесс.
    if let Some(pid) = output_hidden("powershell", &[
        "-NoProfile", "-Command",
        "$p = Get-NetTCPConnection -LocalPort 5000 -State Listen -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty OwningProcess; if ($p) { $p }",
    ]) {
        let pid = pid.trim();
        if pid.chars().all(|c| c.is_ascii_digit()) && !pid.is_empty() {
            let _ = run_hidden("taskkill", &["/PID", pid, "/F"]);
        }
    }
}

pub fn open_url(url: &str) {
    let _ = hidden("cmd", &["/c", "start", "", url])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

const RUN_KEY: &str = "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run";

/// Автозапуск при входе в систему: ключ HKCU\...\Run.
/// Планировщик (schtasks /SC ONLOGON) требует повышенных прав и падает с
/// "Access is denied" без UAC, а Run-ключ пишется от имени пользователя —
/// окна нет, пароля нет, запросов прав нет. pythonw не открывает консоль.
pub fn enable_autostart(app_dir: &Path) -> Result<(), String> {
    let (prog, args) = pythonw().ok_or("Python не найден")?;
    let mut cmdline = String::new();
    cmdline.push('"');
    cmdline.push_str(&prog);
    cmdline.push('"');
    for a in &args {
        cmdline.push(' ');
        cmdline.push_str(a);
    }
    cmdline.push_str(&format!(" \"{}\"", app_dir.join("server.py").display()));
    let code = run_hidden("reg", &[
        "add", RUN_KEY, "/v", "ETS2RadioDJ", "/t", "REG_SZ", "/d", &cmdline, "/f",
    ])?;
    if code != 0 {
        return Err(format!("reg add вернул код {code}"));
    }
    Ok(())
}

pub fn disable_autostart() {
    let _ = run_hidden("reg", &["delete", RUN_KEY, "/v", "ETS2RadioDJ", "/f"]);
}

pub fn autostart_enabled() -> bool {
    output_hidden("reg", &["query", RUN_KEY, "/v", "ETS2RadioDJ"]).is_some()
}

pub fn desktop_shortcut(app_dir: &Path) -> Result<(), String> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let target = app_dir.join("ETS2 Radio DJ.exe");
    if me != target {
        std::fs::create_dir_all(app_dir).ok();
        std::fs::copy(&me, &target).map_err(|e| format!("copy exe: {}", e))?;
    }
    let ps = format!(
        "$ws = New-Object -ComObject WScript.Shell; \
         $d = $ws.SpecialFolders('Desktop'); \
         $sc = $ws.CreateShortcut(\"$d\\ETS2 Radio DJ.lnk\"); \
         $sc.TargetPath = '{}'; \
         $sc.WorkingDirectory = '{}'; \
         $sc.IconLocation = '{},0'; \
         $sc.Description = 'Личное радио YouTube Music для ETS2'; \
         $sc.Save()",
        target.display(),
        app_dir.display(),
        target.display()
    );
    let code = run_hidden("powershell", &[
        "-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &ps,
    ])?;
    if code != 0 {
        return Err(format!("powershell код {}", code));
    }
    Ok(())
}

/// Распаковывает вшитый бандл в папку установки (перезаписывает файлы проекта,
/// пользовательские json не трогает).
pub fn extract_bundle(bundle: &[u8], app_dir: &Path) -> Result<usize, String> {
    let cursor = std::io::Cursor::new(bundle);
    let mut archive = zip::ZipArchive::new(cursor).map_err(|e| format!("zip: {e}"))?;
    std::fs::create_dir_all(app_dir).map_err(|e| format!("папка установки: {e}"))?;
    let mut n = 0usize;
    for i in 0..archive.len() {
        let mut file = archive.by_index(i).map_err(|e| format!("zip: {e}"))?;
        let Some(rel) = file.enclosed_name() else { continue };
        let out = app_dir.join(rel);
        if file.is_dir() { std::fs::create_dir_all(&out).ok(); continue; }
        if let Some(parent) = out.parent() { std::fs::create_dir_all(parent).ok(); }
        let mut f = std::fs::File::create(&out).map_err(|e| format!("{}: {e}", out.display()))?;
        std::io::copy(&mut file, &mut f).map_err(|e| format!("копирование: {e}"))?;
        n += 1;
    }
    // Пользовательские данные из папки, откуда запущен exe
    if let Ok(me) = std::env::current_exe() {
        if let Some(src_dir) = me.parent() {
            if src_dir != app_dir {
                for name in ["config.json", "profiles.json", "active_profile.txt", "history.json",
                             "favorites.json", "playlists.json", "taste.json", "stations.json"] {
                    let (src, dst) = (src_dir.join(name), app_dir.join(name));
                    if src.exists() && !dst.exists() { std::fs::copy(&src, &dst).ok(); }
                }
            }
        }
    }
    Ok(n)
}

/// Путь к логу сервера: pythonw глотает stderr, поэтому все print() идут сюда.
pub fn log_path(app_dir: &Path) -> std::path::PathBuf {
    app_dir.join("server.log")
}

/// Последние n строк лога (без чтения всего файла в память).
pub fn tail_log(app_dir: &Path, n: usize) -> Vec<String> {
    use std::io::{Read, Seek, SeekFrom};
    let path = log_path(app_dir);
    let Ok(mut f) = std::fs::File::open(&path) else {
        return vec![format!("Лог пока пуст: {}", path.display())];
    };
    // путь читается каждый раз — при перезапуске сервера файл пересоздаётся

    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let start = len.saturating_sub(256 * 1024);
    let mut buf = Vec::new();
    if f.seek(SeekFrom::Start(start)).is_ok() && f.read_to_end(&mut buf).is_ok() {
        let text = String::from_utf8_lossy(&buf);
        let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
        if lines.len() > n {
            lines = lines[lines.len() - n..].to_vec();
        }
        lines
    } else {
        Vec::new()
    }
}

/// Открыть папку в Проводнике. Аргумент обязательно в кавычках: без них
/// explorer.exe разбирает путь как список и показывает пустой родительский каталог
/// (симптом: окно «C:\Users\<user>\AppData\Local» без файлов).
pub fn open_folder(dir: &Path) {
    let path = dir.to_string_lossy().to_string();
    // explorer /select, — путь должен существовать; иначе откроем родителя
    let target = if dir.exists() { path.clone() } else {
        dir.parent().map(|p| p.to_string_lossy().to_string()).unwrap_or(path.clone())
    };
    let quoted = format!("\"{target}\"");
    let _ = hidden("explorer.exe", &[quoted.as_str()])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}
