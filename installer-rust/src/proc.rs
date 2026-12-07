// Процессные помощники: pythonw (без окна), порт 5000, планировщик, именованный мьютекс.
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;

pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;
pub const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

/// Одиночный экземпляр лаунчера: второй процесс видит занятый мьютекс и выходит.
/// Держи guard весь срок жизни процесса — иначе мьютекс отпустит.
pub struct SingleInstance(isize);

impl Drop for SingleInstance {
    fn drop(&mut self) {
        #[cfg(windows)]
        unsafe { CloseHandle(self.0) };
    }
}

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn CreateMutexW(attrs: *mut std::ffi::c_void, owned: i32, name: *const u16) -> isize;
    fn GetLastError() -> u32;
    fn CloseHandle(h: isize) -> i32;
}

pub fn try_acquire_named_mutex(name: &str) -> Option<SingleInstance> {
    #[cfg(windows)]
    unsafe {
        use std::os::windows::ffi::OsStrExt;
        let name: Vec<u16> = std::ffi::OsStr::new(name)
            .encode_wide().chain(std::iter::once(0)).collect();
        let h = CreateMutexW(std::ptr::null_mut(), 0, name.as_ptr());
        if h == 0 || GetLastError() == 183 {
            if h != 0 { CloseHandle(h); }
            return None;
        }
        Some(SingleInstance(h))
    }
    #[cfg(not(windows))]
    {
        static TAKEN: Mutex<bool> = Mutex::new(false);
        let mut g = TAKEN.lock().ok()?;
        if *g { return None; }
        *g = true;
        Some(SingleInstance(1))
    }
}

/// Мьютекс одиночного экземпляра лаунчера.
pub fn try_acquire_single_instance() -> Option<SingleInstance> {
    try_acquire_named_mutex("Local\\ETS2RadioDJ_SingleInstance")
}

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

/// pythonw.exe рядом с текущим python; без него безопасного запуска нет.
/// Возвращает (программа, префикс аргументов).
pub fn pythonw() -> Option<(String, Vec<String>)> {
    pythonw_from_where(output_hidden("where", &["pythonw"]).as_deref())
}

/// Чистое правило выбора интерпретатора: только pythonw, без консольного py -3.
fn pythonw_from_where(where_output: Option<&str>) -> Option<(String, Vec<String>)> {
    for line in where_output?.lines() {
        let candidate = line.trim();
        if candidate.is_empty() {
            continue;
        }
        // Алиас Microsoft Store (WindowsApps) - не интерпретатор: запуск
        // открывает магазин или падает. Ищем настоящий pythonw.
        if candidate.to_lowercase().contains("\\windowsapps\\") {
            continue;
        }
        return Some((candidate.to_string(), Vec::new()));
    }
    None
}

fn port_owner_pid() -> Option<String> {
    output_hidden("powershell", &[
        "-NoProfile", "-Command",
        "$p = Get-NetTCPConnection -LocalPort 5000 -State Listen -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty OwningProcess; if ($p) { $p }",
    ]).map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

fn our_child_alive() -> bool {
    if let Ok(mut slot) = SERVER_CHILD.lock() {
        if let Some((_, Some(child))) = slot.as_mut() {
            return child.try_wait().ok().flatten().is_none();
        }
    }
    false
}

pub fn server_up() -> bool {
    let connected = std::net::TcpStream::connect_timeout(
        &"127.0.0.1:5000".parse().unwrap(),
        std::time::Duration::from_millis(250),
    )
    .is_ok();
    if !connected {
        return false;
    }
    // Порт слушает кто-то. Это наш сервер, только если жив наш ребёнок
    // или владелец порта действительно pythonw с server.py.
    if our_child_alive() {
        return true;
    }
    port_owner_pid()
        .map(|pid| port_owner_is_our_server(&pid))
        .unwrap_or(false)
}

/// Запуск сервера в фоне: pythonw, без окна, отвязан от родителя.
/// Дочерний процесс сервера: держим handle, чтобы убить его вместе с лаунчером.
static SERVER_CHILD: Mutex<Option<(u32, Option<std::process::Child>)>> = Mutex::new(None);


// ---------- Job Object: сервер умирает вместе с лаунчером ----------
// JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE: когда закрывается последний handle джобы
// (в т.ч. аварийное завершение лаунчера), Windows убивает все процессы внутри.
// Без этого pythonw переживал закрытие лаунчера и держал порт 5000.
#[cfg(windows)]
mod job {
    use std::os::windows::io::AsRawHandle;

    #[repr(C)]
    struct BasicLimit {
        per_process_user_time_limit: i64,
        per_job_user_time_limit: i64,
        limit_flags: u32,
        minimum_working_set_size: usize,
        maximum_working_set_size: usize,
        active_process_limit: u32,
        affinity: usize,
        priority_class: u32,
        scheduling_class: u32,
    }

    #[repr(C)]
    struct IoCounters {
        a: u64,
        b: u64,
        c: u64,
        d: u64,
        e: u64,
        f: u64,
    }

    #[repr(C)]
    struct ExtendedLimit {
        basic: BasicLimit,
        io: IoCounters,
        process_memory_limit: usize,
        job_memory_limit: usize,
        peak_process_memory: usize,
        peak_job_memory: usize,
    }

    const KILL_ON_JOB_CLOSE: u32 = 0x2000;
    const EXTENDED_LIMIT_INFORMATION: u32 = 9;

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateJobObjectW(attrs: *mut std::ffi::c_void, name: *const u16) -> isize;
        fn SetInformationJobObject(job: isize, class: u32, info: *const std::ffi::c_void, len: u32) -> i32;
        fn AssignProcessToJobObject(job: isize, process: isize) -> i32;
        fn CloseHandle(h: isize) -> i32;
    }

    pub struct Job(isize);

    impl Job {
        pub fn create() -> Option<Job> {
            unsafe {
                let h = CreateJobObjectW(std::ptr::null_mut(), std::ptr::null());
                if h == 0 {
                    return None;
                }
                let mut info: ExtendedLimit = std::mem::zeroed();
                info.basic.limit_flags = KILL_ON_JOB_CLOSE;
                let ok = SetInformationJobObject(
                    h,
                    EXTENDED_LIMIT_INFORMATION,
                    &info as *const _ as *const std::ffi::c_void,
                    std::mem::size_of::<ExtendedLimit>() as u32,
                );
                if ok == 0 {
                    CloseHandle(h);
                    return None;
                }
                Some(Job(h))
            }
        }

        pub fn assign(&self, child: &std::process::Child) -> bool {
            unsafe { AssignProcessToJobObject(self.0, child.as_raw_handle() as isize) != 0 }
        }
    }

    impl Drop for Job {
        fn drop(&mut self) {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

#[cfg(windows)]
static SERVER_JOB: Mutex<Option<job::Job>> = Mutex::new(None);

pub fn spawn_server(app_dir: &Path) -> Result<(), String> {
    if server_up() {
        return Ok(());
    }
    let (prog, mut args) = pythonw().ok_or("Python не найден (нужен python.org или Store)")?;
    args.push(app_dir.join("server.py").to_string_lossy().to_string());
    let argrefs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    // Лог всегда пишем в файл: pythonw не открывает консоль, а print() иначе
    // теряется и в трее было нечего показать.
    let log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(app_dir.join("server.log"))
        .map_err(|e| format!("log: {}", e))?;
    let mut cmd = Command::new(&prog);
    cmd.args(&argrefs)
        .current_dir(app_dir)
        .env("RADIO_CACHE_DIR", app_dir.join("cache"))
        .env("PYTHONUNBUFFERED", "1")
        .stdin(Stdio::null())
        .stdout(log.try_clone().map_err(|e| e.to_string())?)
        .stderr(log)
        .creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP);
    let child = cmd.spawn().map_err(|e| format!("{}: {}", prog, e))?;
    let pid = child.id();
    // Привязываем сервер к Job Object лаунчера: если лаунчер исчезнет
    // (закрытие, крах, диспетчер задач), Windows убьёт pythonw сама.
    #[cfg(windows)]
    {
        if let Ok(mut slot) = SERVER_JOB.lock() {
            if slot.is_none() {
                *slot = job::Job::create();
            }
            if let Some(j) = slot.as_ref() {
                let assigned = j.assign(&child);
                if !assigned {
                    println!("[launcher] job assign failed: {}", std::io::Error::last_os_error());
                }
            } else {
                println!("[launcher] job create failed: {}", std::io::Error::last_os_error());
            }
        }
    }
    if let Ok(mut slot) = SERVER_CHILD.lock() {
        *slot = Some((pid, Some(child)));
    }
    Ok(())
}

/// Наш ли это процесс сервера (тот, что мы сами запустили).
pub fn our_server_pid() -> Option<u32> {
    SERVER_CHILD.lock().ok().and_then(|s| s.as_ref().map(|(pid, _)| *pid))
}

/// Остановить сервер: сначала своего ребёнка, иначе по PID на порту 5000.
pub fn shutdown_server() {
    // child kill
    if let Ok(mut slot) = SERVER_CHILD.lock() {
        if let Some((_, Some(mut child))) = slot.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
    kill_server();
}

/// PID на порту 5000 — только если это наш pythonw server.py.
/// Иначе молча отказываемся: чужой процесс (другая программа на :5000) гасить нельзя,
/// иначе лаунчеры дерутся за порт и «перезапускаются сами по себе».
pub fn port_owner_is_our_server(pid: &str) -> bool {
    let pid = pid.trim();
    if pid.is_empty() || !pid.chars().all(|c| c.is_ascii_digit()) {
        return false;
    }
    let card = output_hidden("powershell", &[
        "-NoProfile", "-Command",
        &format!("(Get-CimInstance Win32_Process -Filter 'ProcessId = {pid}' | Select-Object -ExpandProperty CommandLine)"),
    ]).unwrap_or_default().to_lowercase();
    card.contains("server.py")
}

pub fn kill_server() {
    // Порт 5000 держит наш сервер — гасим по PID, чтобы не попасть в чужой процесс.
    if let Some(pid) = port_owner_pid() {
        if port_owner_is_our_server(&pid) {
            let _ = run_hidden("taskkill", &["/PID", &pid, "/F"]);
        }
    }
}

/// Атомарный перезапуск: сначала свой ребёнок, потом порт, потом подъём.
/// Раньше кнопка делала только kill — супервизор поднимал сервер через ~5с,
/// и это выглядело как «сама перезапускается».
pub fn restart_server(app_dir: &Path) {
    shutdown_server();
    std::thread::sleep(std::time::Duration::from_millis(400));
    let _ = spawn_server(app_dir);
}

/// ShellExecuteW из shell32 — штатный способ открыть URL/папку:
/// без консоли, без cmd.exe, без промежуточных процессов.
#[cfg(windows)]
pub fn shell_open(target: &str) -> bool {
    use std::os::windows::ffi::OsStrExt;
    let to_wide = |s: &str| -> Vec<u16> {
        std::ffi::OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    };
    let op = to_wide("open");
    let file = to_wide(target);
    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(
            hwnd: *mut std::ffi::c_void,
            op: *const u16,
            file: *const u16,
            params: *const u16,
            dir: *const u16,
            show: i32,
        ) -> isize;
    }
    unsafe {
        // 1 = SW_SHOWNORMAL; return > 32 считается успехом
        ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
        ) > 32
    }
}

#[cfg(not(windows))]
pub fn shell_open(_target: &str) -> bool {
    false
}

pub fn open_url(url: &str) {
    if shell_open(url) {
        return;
    }
    // запасной путь без консоли
    let _ = run_hidden("rundll32", &["url.dll,FileProtocolHandler", url]);
}

const RUN_KEY: &str = "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run";

/// Автозапуск при входе в систему: ключ HKCU\...\Run.
/// Планировщик (schtasks /SC ONLOGON) требует повышенных прав и падает с
/// "Access is denied" без UAC, а Run-ключ пишется от имени пользователя —
/// окна нет, пароля нет, запросов прав нет. pythonw не открывает консоль.
pub fn enable_autostart(app_dir: &Path) -> Result<(), String> {
    // Запускаем ЛАУНЧЕР, а не server.py: он держит трей, надзирателя и
    // job-объект, который гасит сервер вместе с собой. Раньше здесь стоял
    // pythonw server.py — и в автозапуске не было ни лаунчера, ни трея.
    let exe = app_dir.join("ETS2 Radio DJ.exe");
    let target = if exe.exists() {
        exe.to_string_lossy().to_string()
    } else {
        // fallback: лаунчер не установлен — запускаем сервер напрямую
        let (prog, args) = pythonw().ok_or("Python не найден")?;
        let mut cmdline = format!("\"{prog}\"");
        for a in &args {
            cmdline.push(' ');
            cmdline.push_str(a);
        }
        cmdline.push_str(&format!(" \"{}\"", app_dir.join("server.py").display()));
        return set_run_key(&cmdline);
    };
    set_run_key(&format!("\"{target}\" --tray"))
}

fn set_run_key(cmdline: &str) -> Result<(), String> {
    let code = run_hidden("reg", &[
        "add", RUN_KEY, "/v", "ETS2RadioDJ", "/t", "REG_SZ", "/d", cmdline, "/f",
    ])?;
    if code != 0 {
        return Err(format!("reg add вернул код {code}"));
    }
    Ok(())
}

pub fn disable_autostart() {
    let _ = run_hidden("reg", &["delete", RUN_KEY, "/v", "ETS2RadioDJ", "/f"]);
}

fn autostart_key_present(query_output: Option<&str>) -> bool {
    // reg query для отсутствующего ключа завершается с кодом 1 и пустым
    // stdout, но output_hidden всё равно возвращает Some("") — поэтому
    // смотрим на содержимое, а не на факт запуска.
    query_output
        .map(|out| out.to_lowercase().contains("ets2radiodj"))
        .unwrap_or(false)
}

pub fn autostart_enabled() -> bool {
    autostart_key_present(output_hidden("reg", &["query", RUN_KEY, "/v", "ETS2RadioDJ"]).as_deref())
}

pub fn deploy_launcher(app_dir: &Path) -> Result<(), String> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let target = app_dir.join("ETS2 Radio DJ.exe");
    if me != target {
        std::fs::create_dir_all(app_dir).ok();
        std::fs::copy(&me, &target).map_err(|e| format!("copy exe: {}", e))?;
    }
    Ok(())
}

pub fn desktop_shortcut(app_dir: &Path) -> Result<(), String> {
    deploy_launcher(app_dir)?;
    let target = app_dir.join("ETS2 Radio DJ.exe");
    let ps = format!(
        "$ws = New-Object -ComObject WScript.Shell; \
         $d = $ws.SpecialFolders('Desktop'); \
         $sc = $ws.CreateShortcut(\"$d\\ETS2 Radio DJ.lnk\"); \
         $sc.TargetPath = '{}'; \
         $sc.WorkingDirectory = '{}'; \
         $sc.IconLocation = '{},0'; \
         $sc.Description = 'Личное радио YouTube Music для ETS2'; \
         $sc.Save()",
        target.display().to_string().replace('\'', "''"),
        app_dir.display().to_string().replace('\'', "''"),
        target.display().to_string().replace('\'', "''")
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
        if file.is_dir() { std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?; continue; }
        if let Some(parent) = out.parent() { std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?; }
        let mut f = std::fs::File::create(&out).map_err(|e| format!("{}: {e}", out.display()))?;
        std::io::copy(&mut file, &mut f).map_err(|e| format!("копирование: {e}"))?;
        n += 1;
    }
    // Неполный бандл не должен ставиться «успешно».
    for required in ["server.py", "index.html", "requirements.txt"] {
        if !app_dir.join(required).exists() {
            return Err(format!("в бандле нет {required}"));
        }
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
    // Открываем папку ТОЛЬКО через ShellExecuteW: он отдаёт задачу Проводнику.
    // Раньше fallback шёл через "cmd /c start <папка>" — а start с папкой
    // открывает КОНСОЛЬ в этой папке (то самое чёрное окно в отчёте), и
    // именно он срабатывал, когда explorer.exe возвращал ошибку.
    let target = if dir.exists() {
        dir.to_path_buf()
    } else {
        dir.parent().map(Path::to_path_buf).unwrap_or_else(|| dir.to_path_buf())
    };
    if shell_open(&target.to_string_lossy()) {
        return;
    }
    // explorer без кавычек — второй вариант, без консоли
    let _ = Command::new("explorer.exe")
        .arg(&target.to_string_lossy().to_string())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}

#[cfg(test)]
mod tests {
    use super::{autostart_key_present, port_owner_is_our_server, pythonw, pythonw_from_where, try_acquire_named_mutex};

    #[test]
    fn autostart_query_without_the_run_key_is_false() {
        assert!(!autostart_key_present(None));
        assert!(!autostart_key_present(Some("")));
        assert!(autostart_key_present(Some(
            "HKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\Run\r\n    ETS2RadioDJ    REG_SZ    \"C:\\x\\ETS2 Radio DJ.exe\" --tray"
        )));
    }

    #[test]
    fn python_fallback_never_uses_console_mode_py_three() {
        let fallback = Some(("py".to_string(), vec!["-3".to_string()]));
        assert_ne!(pythonw(), fallback, "fallback must not invoke console-mode py -3");
    }

    #[test]
    fn pythonw_selection_uses_pythonw_path_and_never_py_three() {
        assert_eq!(
            pythonw_from_where(Some("C:\\Python312\\pythonw.exe\n")),
            Some(("C:\\Python312\\pythonw.exe".to_string(), Vec::new()))
        );
        assert_eq!(pythonw_from_where(None), None);
        assert_eq!(pythonw_from_where(Some("")), None);
        assert_eq!(
            pythonw_from_where(Some(
                "C:\\Users\\u\\AppData\\Local\\Microsoft\\WindowsApps\\pythonw.exe\nC:\\Python312\\pythonw.exe\n"
            )),
            Some(("C:\\Python312\\pythonw.exe".to_string(), Vec::new()))
        );
        assert_ne!(
            pythonw_from_where(Some("py -3")),
            Some(("py".to_string(), vec!["-3".to_string()]))
        );
    }

    #[test]
    fn second_launcher_instance_detects_running_first() {
        // Отдельное тестовое имя — результат не зависит от того,
        // запущен ли сейчас настоящий лаунчер с боевым мьютексом.
        let name = format!("Local\\ETS2RadioDJ_Test_{}", std::process::id());
        let _first = try_acquire_named_mutex(&name)
            .expect("first instance must acquire the mutex");
        assert!(try_acquire_named_mutex(&name).is_none(),
            "second instance must detect the running first one");
    }

    #[test]
    fn port_owner_check_rejects_garbage_and_foreign_pids() {
        assert!(!port_owner_is_our_server(""));
        assert!(!port_owner_is_our_server("abc"));
        // Несуществующий PID — чужой по определению, гасить нельзя.
        assert!(!port_owner_is_our_server("999999"));
    }
}
