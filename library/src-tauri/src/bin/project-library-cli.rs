//! Local, explicit project-library administration. No model or MCP exposure.
use arcgis_pro_agent_desktop_lib::project_library::{self, Library};
use serde_json::json;
use std::{collections::HashMap, env, path::PathBuf};

const HELP: &str = "用法：
  project-library-cli configure --library <完整本地目录> --backup <独立完整本地目录> [--settings <设置文件>]
  project-library-cli import --source <项目目录> [--name <名称>] [--category <分类>] [--tags <标签>] [--notes <说明>] [--status 进行中|已完成|归档] [--settings <设置文件>]
  project-library-cli list [--settings <设置文件>]
  project-library-cli scan --id <项目标识> [--settings <设置文件>]
  project-library-cli update --id <项目标识> [--name <名称>] [--category <分类>] [--tags <标签>] [--notes <说明>] [--status 进行中|已完成|归档] [--settings <设置文件>]
  project-library-cli classify --id <项目标识> --path <项目内相对路径> --role <文件分类> [--editable-source <项目内可编辑源文件>] [--settings <设置文件>]

默认设置文件：%LOCALAPPDATA%\\ArcGISProAgentCommunity\\project-library.json。
导入只复制并逐文件核验；不会删除源目录或备份。清理须在资料库界面分别确认。";

fn parse() -> Result<(String, HashMap<String, String>), String> {
    let mut args = env::args().skip(1);
    let command = args.next().ok_or_else(|| HELP.to_owned())?;
    let allowed: &[&str] = match command.as_str() {
        "configure" => &["--settings", "--library", "--backup"],
        "import" => &[
            "--settings",
            "--source",
            "--name",
            "--category",
            "--tags",
            "--notes",
            "--status",
        ],
        "list" => &["--settings"],
        "scan" => &["--settings", "--id"],
        "update" => &[
            "--settings",
            "--id",
            "--name",
            "--category",
            "--tags",
            "--notes",
            "--status",
        ],
        "classify" => &[
            "--settings",
            "--id",
            "--path",
            "--role",
            "--editable-source",
        ],
        _ => return Err(HELP.to_owned()),
    };
    let mut options = HashMap::new();
    while let Some(key) = args.next() {
        if !allowed.contains(&key.as_str()) {
            return Err(format!("不支持的参数：{key}\n{HELP}"));
        }
        let value = args.next().ok_or_else(|| format!("参数 {key} 缺少值"))?;
        if value.starts_with("--") || options.contains_key(&key) {
            return Err(format!("参数 {key} 缺少值或重复"));
        }
        options.insert(key, value);
    }
    Ok((command, options))
}

fn required(options: &HashMap<String, String>, key: &str) -> Result<String, String> {
    options
        .get(key)
        .cloned()
        .ok_or_else(|| format!("缺少参数 {key}\n{HELP}"))
}

fn settings_path(options: &HashMap<String, String>) -> Result<PathBuf, String> {
    if let Some(path) = options.get("--settings") {
        return Ok(PathBuf::from(path));
    }
    let local_app_data =
        env::var_os("LOCALAPPDATA").ok_or("找不到 LOCALAPPDATA，请指定 --settings")?;
    Ok(PathBuf::from(local_app_data).join("ArcGISProAgentCommunity/project-library.json"))
}

fn run() -> Result<(), String> {
    let (command, options) = parse()?;
    let settings = settings_path(&options)?;
    match command.as_str() {
        "configure" => {
            let library = PathBuf::from(required(&options, "--library")?);
            let backup = PathBuf::from(required(&options, "--backup")?);
            let configured = project_library::configure_at(&settings, library, backup)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&configured).map_err(|e| e.to_string())?
            );
        }
        "import" => {
            let source = PathBuf::from(required(&options, "--source")?);
            let name = options
                .get("--name")
                .cloned()
                .or_else(|| {
                    source
                        .file_name()
                        .map(|part| part.to_string_lossy().into_owned())
                })
                .ok_or("项目源目录缺少可用名称；请指定 --name")?;
            let category = options
                .get("--category")
                .cloned()
                .unwrap_or_else(|| "未分类".into());
            let tags = options.get("--tags").cloned().unwrap_or_default();
            let notes = options.get("--notes").cloned().unwrap_or_default();
            let status = options
                .get("--status")
                .cloned()
                .unwrap_or_else(|| "进行中".into());
            project_library::validate_metadata(&name, &category, &tags, &notes, &status)?;
            let library = project_library::library_at(&settings)?;
            let imported = library.import(&source, &name)?;
            let project = library.update(
                &imported.id,
                imported.revision,
                name,
                category,
                tags,
                notes,
                status,
            )?;
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({
                    "id": project.id, "revision": project.revision, "name": project.name,
                    "category": project.category, "status": project.status, "phase": project.phase,
                    "files": project.assets.len(), "source": project.source,
                    "managed": project.managed, "backup": project.backup,
                    "backupRetained": project.backup_retained
                }))
                .map_err(|e| e.to_string())?
            );
        }
        "list" => {
            let library: Library = project_library::library_at(&settings)?;
            let projects = library.list()?;
            let summary: Vec<_> = projects
                .iter()
                .map(|p| {
                    json!({
                        "id": p.id, "revision": p.revision, "name": p.name,
                        "category": p.category, "status": p.status, "phase": p.phase,
                        "files": p.assets.len(), "managed": p.managed,
                        "backupRetained": p.backup_retained
                    })
                })
                .collect();
            println!(
                "{}",
                serde_json::to_string_pretty(&summary).map_err(|e| e.to_string())?
            );
        }
        "scan" => {
            let id = required(&options, "--id")?;
            let library: Library = project_library::library_at(&settings)?;
            let before = library.load(&id)?;
            let project = library.scan(&id, before.revision)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({
                    "id": project.id, "revision": project.revision, "phase": project.phase,
                    "files": project.assets.len(), "baselineFiles": project.baseline_assets.len(),
                    "managed": project.managed
                }))
                .map_err(|e| e.to_string())?
            );
        }
        "update" => {
            let id = required(&options, "--id")?;
            if !["--name", "--category", "--tags", "--notes", "--status"]
                .iter()
                .any(|key| options.contains_key(*key))
            {
                return Err("至少指定一项要更新的项目说明".into());
            }
            let library: Library = project_library::library_at(&settings)?;
            let before = library.load(&id)?;
            let project = library.update(
                &id,
                before.revision,
                options.get("--name").cloned().unwrap_or(before.name),
                options
                    .get("--category")
                    .cloned()
                    .unwrap_or(before.category),
                options.get("--tags").cloned().unwrap_or(before.tags),
                options.get("--notes").cloned().unwrap_or(before.notes),
                options.get("--status").cloned().unwrap_or(before.status),
            )?;
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({
                    "id": project.id, "revision": project.revision, "name": project.name,
                    "category": project.category, "tags": project.tags, "status": project.status,
                    "phase": project.phase, "files": project.assets.len()
                }))
                .map_err(|e| e.to_string())?
            );
        }
        "classify" => {
            let id = required(&options, "--id")?;
            let path = required(&options, "--path")?;
            let role = required(&options, "--role")?;
            let library: Library = project_library::library_at(&settings)?;
            let before = library.load(&id)?;
            let editable_source = match options.get("--editable-source") {
                Some(value) if value.is_empty() => None,
                Some(value) => Some(value.clone()),
                None => before
                    .assets
                    .iter()
                    .find(|asset| asset.path == path)
                    .and_then(|asset| asset.editable_source.clone()),
            };
            let project = library.classify(&id, before.revision, &path, &role, editable_source)?;
            let asset = project
                .assets
                .iter()
                .find(|asset| asset.path == path)
                .ok_or("文件未登记")?;
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({
                    "id": project.id, "revision": project.revision, "path": asset.path,
                    "role": asset.role, "editableSource": asset.editable_source
                }))
                .map_err(|e| e.to_string())?
            );
        }
        _ => unreachable!(),
    }
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
