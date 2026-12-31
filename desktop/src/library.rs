use crate::{Reply, model};
use anyhow::{Context, Result, ensure};
use std::{fs, path::PathBuf, process::Command};
#[derive(serde::Deserialize)]
struct Entry {
    id: String,
    url: String,
    link: String,
    bytes: u64,
}
fn root() -> Result<PathBuf> {
    let p = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .context("Thiếu thư mục người dùng")?;
    Ok(p.join("vigstudio-lab/models"))
}
fn catalog() -> Vec<Entry> {
    serde_json::from_str(include_str!("../catalog.json")).unwrap()
}
fn fetch(e: &Entry, dir: &std::path::Path) -> Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let file = dir.join(format!("{}.stl", e.id));
    if file.is_file() {
        ensure!(
            file.metadata()?.len() == e.bytes,
            "Tệp đã lưu sai kích thước. Kiểm tra {}",
            file.display()
        );
        model::load(&file)?;
        return Ok(file);
    }
    let tmp = dir.join(format!("{}.{}.part.stl", e.id, std::process::id()));
    let out = fs::File::create_new(&tmp)?;
    let result = (|| -> Result<()> {
        let status = Command::new("curl")
            .args([
                "-q",
                "--proto",
                "=https",
                "--max-time",
                "60",
                "--max-filesize",
                &e.bytes.to_string(),
                "-fsS",
                &e.url,
            ])
            .stdout(out)
            .status()?;
        ensure!(
            status.success() && tmp.metadata()?.len() == e.bytes,
            "Không tải được tệp. Kiểm tra kết nối rồi thử lại."
        );
        model::load(&tmp)?;
        fs::hard_link(&tmp, &file)?;
        Ok(())
    })();
    let _ = fs::remove_file(tmp);
    result?;
    Ok(file)
}
#[tauri::command]
pub fn downloaded() -> Reply<Vec<String>> {
    let dir = root().map_err(|e| e.to_string())?;
    Ok(catalog()
        .into_iter()
        .filter(|e| dir.join(format!("{}.stl", e.id)).is_file())
        .map(|e| e.id)
        .collect())
}
#[tauri::command]
pub async fn library_file(id: String, source: bool) -> Reply<String> {
    let entry = catalog()
        .into_iter()
        .find(|e| e.id == id)
        .ok_or("Mẫu không thuộc thư viện")?;
    if source {
        Command::new("xdg-open")
            .arg(&entry.link)
            .spawn()
            .map_err(|e| e.to_string())?;
        return Ok(String::new());
    }
    tauri::async_runtime::spawn_blocking(move || {
        root()
            .and_then(|dir| fetch(&entry, &dir))
            .map(|p| p.display().to_string())
            .map_err(|e| format!("{e:#}"))
    })
    .await
    .map_err(|e| e.to_string())?
}
#[test]
#[ignore]
fn verify_catalog() {
    let dir = PathBuf::from(
        std::env::var_os("VIG_FIXTURES").unwrap_or_else(|| root().unwrap().into_os_string()),
    );
    for e in catalog() {
        let p = fetch(&e, &dir).unwrap();
        let (m, _) = model::load(&p).unwrap();
        assert!(!m.i.is_empty());
        println!("{} {}", e.id, m.i.len() / 3);
    }
}
