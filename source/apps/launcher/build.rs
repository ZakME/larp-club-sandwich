use std::path::PathBuf;
use std::process::Command;

/// `rc.exe` of the newest Windows SDK here, or the one `RC` names.
fn find_rc() -> PathBuf {
    if let Some(rc) = std::env::var_os("RC").filter(|p| !p.is_empty()) {
        return rc.into();
    }
    let kits = r"C:\Program Files (x86)\Windows Kits\10\bin";
    let mut found: Vec<PathBuf> = std::fs::read_dir(kits).into_iter().flatten().flatten().map(|e| e.path().join("x64").join("rc.exe")).filter(|p| p.is_file()).collect();
    found.sort();
    found.pop().unwrap_or_else(|| "rc.exe".into())
}

fn main() {
    println!("cargo:rerun-if-changed=app.rc");
    println!("cargo:rerun-if-changed=LarpClubSandwich.ico");

    let out_dir = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
    let res = out_dir.join("app.res");
    // The icon only: without a resource compiler the launcher is built all the same.
    match Command::new(find_rc()).args(["/nologo", "/fo"]).arg(&res).arg("app.rc").status() {
        Ok(status) if status.success() => println!("cargo:rustc-link-arg-bins={}", res.display()),
        Ok(status) => println!("cargo:warning=no icon in the launcher: rc.exe failed ({status})"),
        Err(e) => println!("cargo:warning=no icon in the launcher: rc.exe not started ({e})"),
    }
}
