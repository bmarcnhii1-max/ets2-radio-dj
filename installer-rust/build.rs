use std::path::Path;
use std::process::Command;

fn main() {
    let root = Path::new("..");
    // Бандл собирается из актуальных файлов сервера перед каждой сборкой:
    // exe всегда несёт свежий server.py/style.css/app.js, а не забытый zip.
    if root.join("_make_bundle.py").exists() {
        // Падаем, если упаковщик не отработал: иначе в exe уедет старый zip.
        let status = Command::new("python")
            .arg("_make_bundle.py")
            .current_dir(root)
            .status()
            .expect("failed to run _make_bundle.py");
        assert!(status.success(), "_make_bundle.py failed, refusing to embed a stale bundle");
    }
    println!("cargo:rerun-if-changed=../_make_bundle.py");
    println!("cargo:rerun-if-changed=../server.py");
    println!("cargo:rerun-if-changed=../index.html");
    println!("cargo:rerun-if-changed=../static/style.css");
    println!("cargo:rerun-if-changed=../static/app.js");
    println!("cargo:rerun-if-changed=../overlay.html");
    println!("cargo:rerun-if-changed=../smtc_bridge.ps1");

    // Иконка трекается в репо (app.ico), а не в игноре — иначе exe без лого.
    if Path::new("app.ico").exists() {
        let mut res = winres::WindowsResource::new();
        res.set_icon("app.ico");
        res.compile().expect("failed to compile resources");
    } else if Path::new("../install_icon.ico").exists() {
        let mut res = winres::WindowsResource::new();
        res.set_icon("../install_icon.ico");
        res.compile().expect("failed to compile resources");
    }
}
