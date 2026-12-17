use crate::{arcgis_install, project_library};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use tauri_plugin_dialog::DialogExt;

fn validate(path: &Path, database: bool) -> Result<(), String> {
    project_library::ordinary(path)?;
    let suffix = path.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
    if (database && suffix == "gdb" && path.is_dir()) ||
        (!database && matches!(suffix.as_str(), "aprx" | "tif" | "tiff") && path.is_file()) {
        return Ok(())
    }
    Err("请选择本地 APRX、TIFF 文件或整个 .gdb 文件夹。".into())
}

#[tauri::command]
pub async fn inspect_gis(app: tauri::AppHandle, database: bool) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let picker = app.dialog().file();
        let selected = if database {
            picker.set_title("选择整个 .gdb 文件夹").blocking_pick_folder()
        } else {
            picker.set_title("选择受信任的 APRX 或 TIFF").add_filter("ArcGIS", &["aprx", "tif", "tiff"]).blocking_pick_file()
        };
        let Some(chosen) = selected else {return Ok(None)};
        let path = chosen.into_path().map_err(|_| "需要本地路径")?;
        validate(&path, database)?;
        let root = arcgis_install::discover_arcgis(None).map_err(|_| "未检测到 ArcGIS Pro 3.7，可继续使用资料库。")?.root;
        let python = root.join("bin/Python/envs/arcgispro-py3/python.exe");
        project_library::ordinary(&python)?;
        let mut cmd = Command::new(&python);
        cmd.current_dir(root).args(["-I", "-B", "-c", include_str!("check_gis.py")])
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        let mut child = cmd.spawn().map_err(|_| "ArcPy 启动失败，请核对 Pro 默认 Python 环境。")?;
        let mut input = serde_json::to_vec(&path).map_err(|_| "路径格式无效")?;
        input.push(b'\n');
        let mut stdin = child.stdin.take().ok_or("无法读取所选路径")?;
        let sent = stdin.write_all(&input);
        drop(stdin);
        let result = child.wait_with_output().map_err(|_| "核验进程未完成")?;
        if result.status.success() && sent.is_ok() {
            for line in String::from_utf8_lossy(&result.stdout).lines().rev() {
                if let Some(text) = line.strip_prefix("GIS_RESULT=") {
                    return serde_json::from_str::<String>(text).map(Some).map_err(|_| "无法读取核验摘要".into());
                }
            }
        }
        Err("ArcPy 未返回摘要，请检查安装和授权。".into())
    }).await.map_err(|_| "检查已中断")?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restrict_native_inspection_to_selected_types() {
        let tmp=tempfile::tempdir().unwrap();
        for item in ["test.APRX", "a.tif", "b.tiff", "x.py", "file.gdb"] {
            let p=tmp.path().join(item);
            std::fs::write(&p, b"demo").unwrap();
            assert_eq!(validate(&p,false).is_ok(), !matches!(item,"x.py" | "file.gdb"));
            assert!(validate(&p,true).is_err());
        }
        let gdb=tmp.path().join("data.gdb");
        std::fs::create_dir(&gdb).unwrap();
        assert!(validate(&gdb,true).is_ok());
        assert!(validate(&gdb,false).is_err());
    }
}
