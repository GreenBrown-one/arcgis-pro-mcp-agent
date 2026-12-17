//! User-operated local project custody. Never exposed as an AI/MCP tool.
use crate::{app_state::DesktopState, sync::LockExt};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Seek, SeekFrom, Write},
    path::{Component, Path, PathBuf},
    sync::{
        Mutex,
    },
};
use tauri::{Manager, State};
use tauri_plugin_dialog::DialogExt;

type Result<T> = std::result::Result<T, String>;
static OPERATIONS: Mutex<()> = Mutex::new(());
const MAX_FILES: usize = 50_000;
pub fn operation_running() -> bool {
    OPERATIONS.try_lock().is_err()
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LibrarySettings {
    pub library: Option<PathBuf>,
    pub backup: Option<PathBuf>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Asset {
    pub path: String,
    pub size: u64,
    pub sha256: String,
    pub role: String,
    pub editable_source: Option<String>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Project {
    pub schema_version: u32,
    pub id: String,
    pub revision: u64,
    pub name: String,
    pub category: String,
    pub tags: String,
    pub notes: String,
    pub status: String,
    pub phase: String,
    pub created_at: String,
    pub updated_at: String,
    pub source: PathBuf,
    pub managed: PathBuf,
    pub backup: PathBuf,
    pub backup_retained: bool,
    pub assets: Vec<Asset>,
    pub baseline_assets: Vec<Asset>,
}

fn new_id() -> Result<String> {
    let mut bytes = [0_u8; 16];
    getrandom::fill(&mut bytes).map_err(|_| "无法生成项目标识".to_owned())?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

pub fn ordinary(path: &Path) -> Result<()> {
    if !path.is_absolute() {
        return Err("请选择完整本地路径".into());
    }
    #[cfg(windows)]
    if let Some(Component::Prefix(prefix)) = path.components().next() {
        use std::path::Prefix;
        if !matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)) {
            return Err("资料库不接受网络或设备路径".into());
        }
    }
    for ancestor in path.ancestors() {
        if let Ok(meta) = fs::symlink_metadata(ancestor) {
            if meta.file_type().is_symlink() {
                return Err("路径含符号链接，未执行操作".into());
            }
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                if meta.file_attributes() & 0x400 != 0 {
                    return Err("路径含重解析点，未执行操作".into());
                }
            }
        }
    }
    Ok(())
}

fn child(root: &Path, relative: &str) -> Result<PathBuf> {
    let path = Path::new(relative);
    if relative.is_empty()
        || relative.contains(':')
        || path
            .components()
            .any(|p| !matches!(p, Component::Normal(_)))
    {
        return Err("项目清单含非法相对路径".into());
    }
    let result = root.join(path);
    ordinary(&result)?;
    Ok(result)
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T> {
    ordinary(path)?;
    if fs::metadata(path).map_err(|e| e.to_string())?.len() > 32 * 1024 * 1024 {
        return Err("项目清单过大".into());
    }
    serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

fn write_json(path: &Path, value: &impl Serialize) -> Result<()> {
    ordinary(path)?;
    let parent = path.parent().ok_or("缺少父目录")?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let temp = parent.join(format!(".write-{}.tmp", new_id()?));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .map_err(|e| e.to_string())?;
    file.write_all(&serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    file.sync_all().map_err(|e| e.to_string())?;
    drop(file);
    fs::rename(&temp, path).map_err(|e| e.to_string())
}

fn sha(path: &Path) -> Result<String> {
    ordinary(path)?;
    let mut file = fs::File::open(path).map_err(|e| e.to_string())?;
    sha_file(&mut file)
}

fn sha_file(file: &mut fs::File) -> Result<String> {
    file.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
    let mut hash = Sha256::new();
    let mut buffer = [0_u8; 65536];
    loop {
        let n = file.read(&mut buffer).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hash.update(&buffer[..n]);
    }
    Ok(format!("{:x}", hash.finalize()))
}

fn default_role(path: &Path) -> String {
    match path
        .extension()
        .and_then(|x| x.to_str())
        .unwrap_or("")
        .to_lowercase()
        .as_str()
    {
        "aprx" | "pagx" | "lyrx" | "mapx" | "qgz" | "qgs" | "svg" | "pptx" | "xlsx" | "docx" => {
            "可编辑成果"
        }
        "pdf" | "png" | "jpg" | "jpeg" => "交付文件",
        "py" | "r" | "json" | "ipynb" | "ps1" => "参数与代码",
        "md" | "txt" => "设计与说明",
        _ => "原始资料",
    }
    .into()
}

fn inventory(root: &Path) -> Result<Vec<Asset>> {
    fn visit(root: &Path, dir: &Path, assets: &mut Vec<Asset>) -> Result<()> {
        ordinary(dir)?;
        for entry in fs::read_dir(dir).map_err(|e| e.to_string())? {
            let path = entry.map_err(|e| e.to_string())?.path();
            ordinary(&path)?;
            let meta = fs::metadata(&path).map_err(|e| e.to_string())?;
            if meta.is_dir() {
                visit(root, &path, assets)?;
            } else if meta.is_file() {
                if path.extension().is_some_and(|e| e == "lock") {
                    return Err("项目有锁文件，请关闭 ArcGIS/编辑程序，确认锁释放后重试".into());
                }
                if assets.len() >= MAX_FILES {
                    return Err("文件超过 50000 个，请按项目拆分迁入".into());
                }
                let relative = path
                    .strip_prefix(root)
                    .map_err(|e| e.to_string())?
                    .to_str()
                    .ok_or("文件名无法表示")?
                    .to_owned();
                assets.push(Asset {
                    path: relative,
                    size: meta.len(),
                    sha256: sha(&path)?,
                    role: default_role(&path),
                    editable_source: None,
                });
            }
        }
        Ok(())
    }
    let mut assets = Vec::new();
    visit(root, root, &mut assets)?;
    assets.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(assets)
}

fn verify(root: &Path, assets: &[Asset]) -> Result<()> {
    let current = inventory(root)?;
    if current.len() != assets.len()
        || current
            .iter()
            .zip(assets)
            .any(|(a, b)| a.path != b.path || a.size != b.size || a.sha256 != b.sha256)
    {
        return Err("文件已新增、删除或修改，核验不一致；未执行清理，请保留备份".into());
    }
    Ok(())
}

fn directory_tree(root: &Path) -> Result<Vec<String>> {
    fn visit(root: &Path, dir: &Path, result: &mut Vec<String>) -> Result<()> {
        ordinary(dir)?;
        for entry in fs::read_dir(dir).map_err(|e| e.to_string())? {
            let path = entry.map_err(|e| e.to_string())?.path();
            ordinary(&path)?;
            if path.is_dir() {
                if result.len() >= MAX_FILES {
                    return Err("目录过多，请拆分项目".into());
                }
                result.push(
                    path.strip_prefix(root)
                        .map_err(|e| e.to_string())?
                        .to_str()
                        .ok_or("目录名无法表示")?
                        .to_owned(),
                );
                visit(root, &path, result)?;
            }
        }
        Ok(())
    }
    let mut result = Vec::new();
    visit(root, root, &mut result)?;
    result.sort();
    Ok(result)
}

fn copy_verified(source: &Path, target: &Path, assets: &[Asset]) -> Result<()> {
    ordinary(target)?;
    fs::create_dir_all(target).map_err(|e| e.to_string())?;
    let directories = directory_tree(source)?;
    for directory in &directories {
        fs::create_dir_all(child(target, directory)?).map_err(|e| e.to_string())?;
    }
    for asset in assets {
        let from = child(source, &asset.path)?;
        let to = child(target, &asset.path)?;
        fs::create_dir_all(to.parent().ok_or("目录无效")?).map_err(|e| e.to_string())?;
        if to.exists() {
            if sha(&to)? == asset.sha256 {
                continue;
            }
            return Err("已有副本与原文件不符，未覆盖；请保留副本并检查".into());
        }
        let mut input = fs::File::open(&from).map_err(|e| e.to_string())?;
        let mut output = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&to)
            .map_err(|e| e.to_string())?;
        std::io::copy(&mut input, &mut output).map_err(|e| e.to_string())?;
        output.sync_all().map_err(|e| e.to_string())?;
    }
    verify(target, assets)?;
    if directory_tree(source)? != directories || directory_tree(target)? != directories {
        return Err("目录结构已变化，复制未通过核验；副本已保留".into());
    }
    Ok(())
}

pub struct Library {
    pub root: PathBuf,
    pub backups: PathBuf,
}
pub fn validate_metadata(
    name: &str,
    category: &str,
    tags: &str,
    notes: &str,
    status: &str,
) -> Result<()> {
    if name.trim().is_empty()
        || name.len() > 300
        || category.len() > 100
        || tags.len() > 1000
        || notes.len() > 100_000
        || !["进行中", "已完成", "归档"].contains(&status)
    {
        return Err("项目说明或分类不符合要求".into());
    }
    Ok(())
}
impl Library {
    fn lock(&self) -> Result<fs::File> {
        let path = self.root.join(".library.lock");
        ordinary(&path)?;
        let mut options = fs::OpenOptions::new();
        options.read(true).write(true).create(true).truncate(false);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            options.share_mode(0);
        }
        options
            .open(path)
            .map_err(|_| "另一个工作台正在修改项目库，请稍后重试".into())
    }
    pub fn new(root: PathBuf, backups: PathBuf) -> Result<Self> {
        ordinary(&root)?;
        ordinary(&backups)?;
        fs::create_dir_all(&root).map_err(|e| e.to_string())?;
        fs::create_dir_all(&backups).map_err(|e| e.to_string())?;
        let root = fs::canonicalize(root).map_err(|e| e.to_string())?;
        let backups = fs::canonicalize(backups).map_err(|e| e.to_string())?;
        if root.starts_with(&backups) || backups.starts_with(&root) {
            return Err("项目库与备份位置必须相互独立，不能互相包含".into());
        }
        Ok(Self { root, backups })
    }
    fn folder(&self, project_id: &str) -> Result<PathBuf> {
        if project_id.len() != 32 || !project_id.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err("项目标识无效".into());
        }
        child(&self.root, project_id)
    }
    pub fn load(&self, project_id: &str) -> Result<Project> {
        let folder = self.folder(project_id)?;
        let p: Project = read_json(&folder.join("project.json"))?;
        if p.id != project_id
            || p.schema_version != 1
            || p.managed != folder.join("files")
            || p.backup != self.backups.join(project_id).join("files")
        {
            return Err("项目清单路径不匹配；请恢复原库和备份设置".into());
        }
        ordinary(&p.source)?;
        if p.source.starts_with(&self.root)
            || self.root.starts_with(&p.source)
            || p.source.starts_with(&self.backups)
            || self.backups.starts_with(&p.source)
        {
            return Err("项目源路径与库或备份重叠".into());
        }
        for a in &p.assets {
            child(&p.managed, &a.path)?;
        }
        Ok(p)
    }
    pub fn list(&self) -> Result<Vec<Project>> {
        let mut result = Vec::new();
        for entry in fs::read_dir(&self.root).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            if entry.path().join("project.json").is_file() {
                result.push(self.load(&entry.file_name().to_string_lossy())?);
            }
        }
        result.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        Ok(result)
    }
    pub fn save(&self, p: &mut Project) -> Result<()> {
        let folder = self.folder(&p.id)?;
        p.revision += 1;
        p.updated_at = Utc::now().to_rfc3339();
        write_json(
            &folder
                .join("history")
                .join(format!("{:08}.json", p.revision)),
            p,
        )?;
        write_json(&folder.join("project.json"), p)
    }
    pub fn import(&self, source: &Path, name: &str) -> Result<Project> {
        let _lock = self.lock()?;
        ordinary(source)?;
        let source = fs::canonicalize(source).map_err(|e| e.to_string())?;
        if !source.is_dir()
            || source.starts_with(&self.root)
            || self.root.starts_with(&source)
            || source.starts_with(&self.backups)
            || self.backups.starts_with(&source)
        {
            return Err("源项目与项目库、备份不能互相包含".into());
        }
        let assets = inventory(&source)?;
        if assets.is_empty() {
            return Err("源项目没有文件".into());
        }
        let project_id = new_id()?;
        let folder = self.folder(&project_id)?;
        let mut p = Project {
            schema_version: 1,
            id: project_id.clone(),
            revision: 0,
            name: name.into(),
            category: "未分类".into(),
            tags: String::new(),
            notes: String::new(),
            status: "进行中".into(),
            phase: "备份中".into(),
            created_at: Utc::now().to_rfc3339(),
            updated_at: String::new(),
            source,
            managed: folder.join("files"),
            backup: self.backups.join(&project_id).join("files"),
            backup_retained: true,
            baseline_assets: assets.clone(),
            assets,
        };
        self.save(&mut p)?;
        // Failure leaves originals and any partial copy intact; never silently deletes them.
        copy_verified(&p.source, &p.backup, &p.assets)?;
        write_json(
            &p.backup
                .parent()
                .ok_or("备份目录无效")?
                .join("backup-manifest.json"),
            &p,
        )?;
        p.phase = "迁入中".into();
        self.save(&mut p)?;
        copy_verified(&p.backup, &p.managed, &p.assets)?;
        verify(&p.source, &p.assets)?;
        p.phase = "待确认迁入".into();
        self.save(&mut p)?;
        Ok(p)
    }
    pub fn resume_import(&self, id: &str, revision: u64) -> Result<Project> {
        let _lock = self.lock()?;
        let mut p = self.check_revision(id, revision)?;
        if !["备份中", "迁入中"].contains(&p.phase.as_str()) {
            return Err("无需恢复迁入".into());
        }
        verify(&p.source, &p.assets)?;
        copy_verified(&p.source, &p.backup, &p.assets)?;
        write_json(
            &p.backup
                .parent()
                .ok_or("备份目录无效")?
                .join("backup-manifest.json"),
            &p,
        )?;
        p.phase = "迁入中".into();
        self.save(&mut p)?;
        copy_verified(&p.backup, &p.managed, &p.assets)?;
        verify(&p.source, &p.assets)?;
        p.phase = "待确认迁入".into();
        self.save(&mut p)?;
        Ok(p)
    }
    fn check_revision(&self, id: &str, revision: u64) -> Result<Project> {
        let p = self.load(id)?;
        if p.revision != revision {
            return Err("项目已被其他操作更新，请刷新后重试".into());
        }
        Ok(p)
    }
    pub fn update(
        &self,
        id: &str,
        revision: u64,
        name: String,
        category: String,
        tags: String,
        notes: String,
        status: String,
    ) -> Result<Project> {
        let _lock = self.lock()?;
        validate_metadata(&name, &category, &tags, &notes, &status)?;
        let mut p = self.check_revision(id, revision)?;
        p.name = name;
        p.category = category;
        p.tags = tags;
        p.notes = notes;
        p.status = status;
        self.save(&mut p)?;
        Ok(p)
    }
    pub fn classify(
        &self,
        id: &str,
        revision: u64,
        path: &str,
        role: &str,
        editable_source: Option<String>,
    ) -> Result<Project> {
        let _lock = self.lock()?;
        if ![
            "原始资料",
            "设计与说明",
            "参数与代码",
            "可编辑成果",
            "交付文件",
            "其他",
        ]
        .contains(&role)
        {
            return Err("资源分类无效".into());
        }
        let mut p = self.check_revision(id, revision)?;
        if let Some(ref source) = editable_source {
            if source == path
                || !p
                    .assets
                    .iter()
                    .any(|a| &a.path == source && a.role == "可编辑成果")
            {
                return Err("请选择项目内的可编辑源文件".into());
            }
        }
        let a = p
            .assets
            .iter_mut()
            .find(|a| a.path == path)
            .ok_or("文件未登记")?;
        a.role = role.into();
        a.editable_source = editable_source;
        self.save(&mut p)?;
        Ok(p)
    }
    pub fn confirm_move(&self, id: &str, revision: u64, reviewed: bool) -> Result<Project> {
        let _lock = self.lock()?;
        let mut p = self.check_revision(id, revision)?;
        if !["待确认迁入", "清理原位置中"].contains(&p.phase.as_str()) || !reviewed {
            return Err("请先打开库内项目，确认文件和外部数据引用可用".into());
        }
        verify(&p.managed, &p.baseline_assets)?;
        verify(&p.backup, &p.baseline_assets)?;
        if p.phase == "清理原位置中" {
            verify_remaining(&p.source, &p.baseline_assets)?;
        } else {
            verify(&p.source, &p.baseline_assets)?;
        }
        p.phase = "清理原位置中".into();
        self.save(&mut p)?;
        // Delete only the verified snapshot files, never recursively delete a source folder.
        remove_snapshot(&p.source, &p.baseline_assets)?;
        p.phase = "已迁入".into();
        self.save(&mut p)?;
        Ok(p)
    }
    pub fn delete_backup(&self, id: &str, revision: u64, confirmed: bool) -> Result<Project> {
        let _lock = self.lock()?;
        let mut p = self.check_revision(id, revision)?;
        if !["已迁入", "删除备份中"].contains(&p.phase.as_str()) || !p.backup_retained || !confirmed
        {
            return Err("须确认迁入并明确确认删除该项目备份".into());
        }
        // Managed contents may legitimately be edited later. Keep the baseline backup
        // whenever it is no longer identical; automatic cleanup must not discard history.
        verify(&p.managed, &p.baseline_assets)?;
        if p.phase == "删除备份中" {
            verify_remaining(&p.backup, &p.baseline_assets)?;
        } else {
            verify(&p.backup, &p.baseline_assets)?;
        }
        p.phase = "删除备份中".into();
        self.save(&mut p)?;
        remove_snapshot(&p.backup, &p.baseline_assets)?;
        p.backup_retained = false;
        p.phase = "已迁入".into();
        self.save(&mut p)?;
        Ok(p)
    }
    pub fn scan(&self, id: &str, revision: u64) -> Result<Project> {
        let _lock = self.lock()?;
        let mut p = self.check_revision(id, revision)?;
        if !["待确认迁入", "已迁入"].contains(&p.phase.as_str()) {
            return Err("请先完成迁入核验".into());
        }
        let mut assets = inventory(&p.managed)?;
        for a in &mut assets {
            if let Some(old) = p.assets.iter().find(|x| x.path == a.path) {
                a.role = old.role.clone();
                a.editable_source = old.editable_source.clone();
            }
        }
        let editable: std::collections::HashSet<String> = assets
            .iter()
            .filter(|a| a.role == "可编辑成果")
            .map(|a| a.path.clone())
            .collect();
        for a in &mut assets {
            if a.editable_source
                .as_ref()
                .is_some_and(|s| !editable.contains(s))
            {
                a.editable_source = None;
            }
        }
        p.assets = assets;
        self.save(&mut p)?;
        Ok(p)
    }
    pub fn asset_path(&self, id: &str, path: Option<&str>) -> Result<PathBuf> {
        let p = self.load(id)?;
        let target = if let Some(path) = path {
            if !p.assets.iter().any(|a| a.path == path) {
                return Err("文件未登记".into());
            }
            child(&p.managed, path)?
        } else {
            p.managed
        };
        ordinary(&target)?;
        if !target.exists() {
            return Err("库内文件不存在，未尝试打开原位置或外部链接".into());
        }
        Ok(target)
    }
    pub fn export(&self, id: &str, parent: &Path) -> Result<PathBuf> {
        let _lock = self.lock()?;
        let p = self.load(id)?;
        ordinary(parent)?;
        let parent = fs::canonicalize(parent).map_err(|e| e.to_string())?;
        if parent.starts_with(&self.root)
            || parent.starts_with(&self.backups)
            || parent.starts_with(&p.source)
        {
            return Err("交付包须放在项目库、原项目和备份以外的位置".into());
        }
        if !["待确认迁入", "已迁入"].contains(&p.phase.as_str()) {
            return Err("项目尚未完成迁入核验".into());
        }
        let target = parent.join(format!("project-{}-{}", p.id, new_id()?));
        let mut assets = inventory(&p.managed)?;
        for a in &mut assets {
            if let Some(old) = p.assets.iter().find(|x| x.path == a.path) {
                a.role = old.role.clone();
                a.editable_source = old.editable_source.clone();
            }
        }
        copy_verified(&p.managed, &target.join("files"), &assets)?;
        verify(&p.managed, &assets)?;
        write_json(
            &target.join("project-index.json"),
            &serde_json::json!({"schemaVersion":1,"name":p.name,"category":p.category,"tags":p.tags,"notes":p.notes,"assets":assets,"exportedAt":Utc::now().to_rfc3339(),"externalDependenciesVerified":false}),
        )?;
        fs::write(target.join("README.txt"),"本包包含项目目录内的全部文件、可编辑源文件和交付副本，未包含迁移备份。\n打开 files 目录中的源文件进行编辑。project-index.json 记录分类、来源配对和文件校验值。\nArcGIS/QGIS/Office 的目录外数据引用、字体和插件依赖未自动打包或修复，正式交付前请在接收环境打开核查。\n").map_err(|e|e.to_string())?;
        Ok(target)
    }
}

fn verify_remaining(root: &Path, assets: &[Asset]) -> Result<()> {
    ordinary(root)?;
    if !root.exists() {
        return Ok(());
    }
    for file in inventory(root)? {
        if !assets
            .iter()
            .any(|a| a.path == file.path && a.size == file.size && a.sha256 == file.sha256)
        {
            return Err("中断目录内有新增或变化的文件，未继续清理".into());
        }
    }
    Ok(())
}

#[cfg(windows)]
fn open_verified_snapshot_file(path: &Path) -> Result<fs::File> {
    use std::os::windows::fs::OpenOptionsExt;
    use windows::Win32::{Foundation::GENERIC_READ, Storage::FileSystem::DELETE};

    ordinary(path)?;
    let mut options = fs::OpenOptions::new();
    // Keep the verified object exclusive: no writer, reader, rename or replacement.
    // DELETE_ON_CLOSE is deliberately absent; a mismatch must preserve the file.
    options
        .read(true)
        .access_mode(GENERIC_READ.0 | DELETE.0)
        .share_mode(0);
    options
        .open(path)
        .map_err(|_| "文件正在被使用或不允许清理；请关闭占用程序后重试，副本保留".into())
}

#[cfg(windows)]
fn mark_snapshot_deleted(file: &fs::File) -> Result<()> {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::{
        Foundation::HANDLE,
        Storage::FileSystem::{
            FILE_DISPOSITION_INFO, FileDispositionInfo, SetFileInformationByHandle,
        },
    };

    let disposition = FILE_DISPOSITION_INFO { DeleteFile: true };
    // This marks the same object whose contents were hashed. Never delete by its path.
    unsafe {
        SetFileInformationByHandle(
            HANDLE(file.as_raw_handle()),
            FileDispositionInfo,
            std::ptr::from_ref(&disposition).cast(),
            std::mem::size_of::<FILE_DISPOSITION_INFO>() as u32,
        )
    }
    .map_err(|_| "文件不允许清理，已停止；副本保留".into())
}

#[cfg(windows)]
fn remove_verified_snapshot_file(path: &Path, expected_sha256: &str) -> Result<()> {
    let mut file = open_verified_snapshot_file(path)?;
    if sha_file(&mut file)? != expected_sha256 {
        return Err("清理时发现文件变化，已停止；其余副本保留".into());
    }
    mark_snapshot_deleted(&file)?;
    drop(file);
    Ok(())
}

#[cfg(not(windows))]
fn remove_verified_snapshot_file(_path: &Path, _expected_sha256: &str) -> Result<()> {
    Err("当前平台不支持同一文件句柄的安全清理；原文件与副本保留".into())
}
fn remove_snapshot(root: &Path, assets: &[Asset]) -> Result<()> {
    ordinary(root)?;
    for asset in assets {
        let path = child(root, &asset.path)?;
        if !path.exists() {
            continue;
        }
        remove_verified_snapshot_file(&path, &asset.sha256)?;
    }
    let mut dirs: Vec<_> = assets
        .iter()
        .filter_map(|a| child(root, &a.path).ok())
        .flat_map(|p| {
            p.ancestors()
                .skip(1)
                .filter(|d| d.starts_with(root))
                .map(Path::to_path_buf)
                .collect::<Vec<_>>()
        })
        .collect();
    dirs.sort_by_key(|p| std::cmp::Reverse(p.components().count()));
    dirs.dedup();
    for d in dirs {
        ordinary(&d)?;
        let _ = fs::remove_dir(d);
    }
    Ok(())
}

fn settings_path(state: &DesktopState) -> PathBuf {
    state
        .local_app_data()
        .join("ArcGISProAgentCommunity/project-library.json")
}
pub fn settings_at(path: &Path) -> Result<LibrarySettings> {
    ordinary(path)?;
    if path.exists() {
        read_json(path)
    } else {
        Ok(LibrarySettings::default())
    }
}

/// Configure the same local library used by the desktop UI. The paths are the
/// final ProjectLibrary and ProjectBackups directories, not their parents.
pub fn configure_at(path: &Path, root: PathBuf, backups: PathBuf) -> Result<LibrarySettings> {
    ordinary(path)?;
    let current = settings_at(path)?;
    let matches_current = |requested: &Path, previous: &Path| -> Result<bool> {
        ordinary(requested)?;
        let resolved = if requested.exists() {
            fs::canonicalize(requested).map_err(|e| e.to_string())?
        } else {
            requested.to_path_buf()
        };
        Ok(resolved == previous)
    };
    if let Some(old) = &current.library {
        if !matches_current(&root, old)? {
            return Err("已有资料库设置；命令行不会改写原库或备份路径".into());
        }
    }
    if let Some(old) = &current.backup {
        if !matches_current(&backups, old)? {
            return Err("已有资料库设置；命令行不会改写原库或备份路径".into());
        }
    }
    let library = Library::new(root, backups)?;
    if path.starts_with(&library.root) || path.starts_with(&library.backups) {
        return Err("设置文件须放在项目库与备份目录之外".into());
    }
    let configured = LibrarySettings {
        library: Some(library.root),
        backup: Some(library.backups),
    };
    write_json(path, &configured)?;
    Ok(configured)
}

pub fn library_at(path: &Path) -> Result<Library> {
    let s = settings_at(path)?;
    Library::new(
        s.library.ok_or("请先设置项目库位置")?,
        s.backup.ok_or("请先设置独立备份位置")?,
    )
}
fn settings(state: &DesktopState) -> Result<LibrarySettings> {
    settings_at(&settings_path(state))
}
fn library(state: &DesktopState) -> Result<Library> {
    library_at(&settings_path(state))
}

#[tauri::command]
pub async fn library_settings(state: State<'_, DesktopState>) -> Result<LibrarySettings> {
    settings(&state)
}

#[tauri::command]
pub async fn library_configure(app: tauri::AppHandle, kind: String) -> Result<LibrarySettings> {
    tauri::async_runtime::spawn_blocking(move || {
        if !["library", "backup"].contains(&kind.as_str()) {
            return Err("位置类型无效".into());
        }
        let chosen = app
            .dialog()
            .file()
            .set_title("选择存放位置；程序会在其中建立专用子目录")
            .blocking_pick_folder();
        let Some(chosen) = chosen else {
            return settings(&app.state::<DesktopState>());
        };
        let path = chosen.into_path().map_err(|_| "必须选择本地目录")?;
        ordinary(&path)?;
        let _guard = OPERATIONS.lock_recover();
        let state = app.state::<DesktopState>();
        let mut s = settings(&state)?;
        if let (Some(root), Some(backup)) = (&s.library, &s.backup) {
            if !Library::new(root.clone(), backup.clone())?
                .list()?
                .is_empty()
            {
                return Err("已有项目时不能直接改库位置；请保留原设置，避免备份和项目失联".into());
            }
        }
        let path = path.join(if kind == "library" {
            "ProjectLibrary"
        } else {
            "ProjectBackups"
        });
        ordinary(&path)?;
        fs::create_dir_all(&path).map_err(|e| e.to_string())?;
        let path = fs::canonicalize(path).map_err(|e| e.to_string())?;
        if kind == "library" {
            s.library = Some(path)
        } else {
            s.backup = Some(path)
        }
        if let (Some(root), Some(backup)) = (&s.library, &s.backup) {
            Library::new(root.clone(), backup.clone())?;
        }
        write_json(&settings_path(&state), &s)?;
        Ok(s)
    })
    .await
    .map_err(|_| "位置选择未完成")?
}

#[tauri::command]
pub async fn library_list(app: tauri::AppHandle) -> Result<Vec<Project>> {
    tauri::async_runtime::spawn_blocking(move || {
        let _g = OPERATIONS.lock_recover();
        library(&app.state::<DesktopState>())?.list()
    })
    .await
    .map_err(|_| "读取项目未完成")?
}

#[tauri::command]
pub async fn library_import(app: tauri::AppHandle) -> Result<Option<Project>> {
    tauri::async_runtime::spawn_blocking(move || {
        let chosen = app
            .dialog()
            .file()
            .set_title("选择一个项目源文件夹：先备份并核验，原文件暂不删除")
            .blocking_pick_folder();
        let Some(chosen) = chosen else {
            return Ok(None);
        };
        let path = chosen.into_path().map_err(|_| "必须选择本地目录")?;
        let name = path
            .file_name()
            .ok_or("不能迁入磁盘根目录")?
            .to_string_lossy()
            .to_string();
        let _g = OPERATIONS.lock_recover();
        library(&app.state::<DesktopState>())?
            .import(&path, &name)
            .map(Some)
    })
    .await
    .map_err(|_| "迁入任务中断；请保留原文件与已有副本")?
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Edit {
    pub id: String,
    pub revision: u64,
    pub name: String,
    pub category: String,
    pub tags: String,
    pub notes: String,
    pub status: String,
}
#[tauri::command]
pub async fn library_update(app: tauri::AppHandle, edit: Edit) -> Result<Project> {
    tauri::async_runtime::spawn_blocking(move || {
        let _g = OPERATIONS.lock_recover();
        library(&app.state::<DesktopState>())?.update(
            &edit.id,
            edit.revision,
            edit.name,
            edit.category,
            edit.tags,
            edit.notes,
            edit.status,
        )
    })
    .await
    .map_err(|_| "保存未完成")?
}
#[tauri::command]
pub async fn library_classify(
    app: tauri::AppHandle,
    id: String,
    revision: u64,
    path: String,
    role: String,
    editable_source: Option<String>,
) -> Result<Project> {
    tauri::async_runtime::spawn_blocking(move || {
        let _g = OPERATIONS.lock_recover();
        library(&app.state::<DesktopState>())?.classify(
            &id,
            revision,
            &path,
            &role,
            editable_source,
        )
    })
    .await
    .map_err(|_| "分类未保存")?
}
#[tauri::command]
pub async fn library_confirm_move(
    app: tauri::AppHandle,
    id: String,
    revision: u64,
    reviewed: bool,
) -> Result<Project> {
    tauri::async_runtime::spawn_blocking(move || {
        let _g = OPERATIONS.lock_recover();
        library(&app.state::<DesktopState>())?.confirm_move(&id, revision, reviewed)
    })
    .await
    .map_err(|_| "迁入确认未完成；副本已保留")?
}
#[tauri::command]
pub async fn library_delete_backup(
    app: tauri::AppHandle,
    id: String,
    revision: u64,
    confirmed: bool,
) -> Result<Project> {
    tauri::async_runtime::spawn_blocking(move || {
        let _g = OPERATIONS.lock_recover();
        library(&app.state::<DesktopState>())?.delete_backup(&id, revision, confirmed)
    })
    .await
    .map_err(|_| "备份清理未完成")?
}
#[tauri::command]
pub async fn library_open(
    app: tauri::AppHandle,
    id: String,
    path: Option<String>,
    reveal: bool,
) -> Result<()> {
    let target = library(&app.state::<DesktopState>())?.asset_path(&id, path.as_deref())?;
    let extension = target
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    let supported = [
        "aprx", "pagx", "lyrx", "mapx", "qgz", "qgs", "pdf", "svg", "png", "jpg", "jpeg", "pptx",
        "xlsx", "docx", "md", "txt", "csv",
    ];
    let target = if target.is_dir() {
        target
    } else if reveal || !supported.contains(&extension.as_str()) {
        target.parent().ok_or("目录无效")?.to_path_buf()
    } else {
        target
    };
    tauri_plugin_opener::open_path(target, None::<&str>)
        .map_err(|_| "系统未能打开；请从项目目录中手动打开".into())
}
#[tauri::command]
pub async fn library_export(app: tauri::AppHandle, id: String) -> Result<Option<PathBuf>> {
    tauri::async_runtime::spawn_blocking(move || {
        let chosen = app
            .dialog()
            .file()
            .set_title("选择完整交付包保存位置（包含项目内原始资料和可编辑文件）")
            .blocking_pick_folder();
        let Some(chosen) = chosen else {
            return Ok(None);
        };
        let path = chosen.into_path().map_err(|_| "必须选择本地目录")?;
        let _g = OPERATIONS.lock_recover();
        library(&app.state::<DesktopState>())?
            .export(&id, &path)
            .map(Some)
    })
    .await
    .map_err(|_| "交付包未完成；原项目与备份未删除")?
}

#[tauri::command]
pub async fn library_resume(app: tauri::AppHandle, id: String, revision: u64) -> Result<Project> {
    tauri::async_runtime::spawn_blocking(move || {
        let _g = OPERATIONS.lock_recover();
        library(&app.state::<DesktopState>())?.resume_import(&id, revision)
    })
    .await
    .map_err(|_| "恢复迁入未完成，副本保留")?
}

#[tauri::command]
pub async fn library_scan(app: tauri::AppHandle, id: String, revision: u64) -> Result<Project> {
    tauri::async_runtime::spawn_blocking(move || {
        let _g = OPERATIONS.lock_recover();
        library(&app.state::<DesktopState>())?.scan(&id, revision)
    })
    .await
    .map_err(|_| "文件清单刷新未完成")?
}

#[cfg(all(test, windows))]
mod snapshot_cleanup_tests {
    use super::*;

    fn snapshot_fixture() -> (tempfile::TempDir, PathBuf, String) {
        let temp = tempfile::Builder::new()
            .prefix("library-snapshot-cleanup-")
            .tempdir()
            .unwrap();
        let path = temp.path().join("snapshot.txt");
        fs::write(&path, b"verified baseline").unwrap();
        let expected = sha(&path).unwrap();
        (temp, path, expected)
    }

    #[test]
    fn held_verified_object_blocks_path_replacement_before_deletion() {
        let (_temp, path, expected) = snapshot_fixture();
        let renamed = path.with_file_name("renamed-old.txt");
        let mut held = open_verified_snapshot_file(&path).unwrap();
        assert_eq!(sha_file(&mut held).unwrap(), expected);
        assert!(fs::rename(&path, &renamed).is_err());
        assert!(fs::remove_file(&path).is_err());
        assert!(fs::write(&path, b"new unbacked replacement").is_err());
        assert_eq!(sha_file(&mut held).unwrap(), expected);
        mark_snapshot_deleted(&held).unwrap();
        drop(held);
        assert!(!path.exists());
        assert!(!renamed.exists());
    }

    #[test]
    fn active_reader_or_writer_blocks_cleanup_and_closed_handle_allows_retry() {
        for writable in [false, true] {
            let (_temp, path, expected) = snapshot_fixture();
            let held = fs::OpenOptions::new()
                .read(true)
                .write(writable)
                .open(&path)
                .unwrap();
            assert!(remove_verified_snapshot_file(&path, &expected).is_err());
            assert_eq!(fs::read(&path).unwrap(), b"verified baseline");
            drop(held);
            remove_verified_snapshot_file(&path, &expected).unwrap();
            assert!(!path.exists());
        }
    }

    #[test]
    fn changed_contents_are_never_marked_for_deletion() {
        let (_temp, path, expected) = snapshot_fixture();
        fs::write(&path, b"changed after baseline").unwrap();
        assert!(remove_verified_snapshot_file(&path, &expected).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"changed after baseline");
    }

    #[test]
    fn replacement_before_open_is_preserved_when_it_is_not_the_baseline() {
        let (_temp, path, expected) = snapshot_fixture();
        let renamed = path.with_file_name("previous-snapshot.txt");
        fs::rename(&path, &renamed).unwrap();
        fs::write(&path, b"new unbacked data").unwrap();
        assert!(remove_verified_snapshot_file(&path, &expected).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"new unbacked data");
        assert_eq!(fs::read(&renamed).unwrap(), b"verified baseline");
    }

    #[test]
    fn readonly_file_is_preserved_without_changing_its_attributes() {
        let (_temp, path, expected) = snapshot_fixture();
        let mut permissions = fs::metadata(&path).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&path, permissions).unwrap();
        assert!(remove_verified_snapshot_file(&path, &expected).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"verified baseline");
        assert!(fs::metadata(&path).unwrap().permissions().readonly());
        let mut permissions = fs::metadata(&path).unwrap().permissions();
        permissions.set_readonly(false);
        fs::set_permissions(&path, permissions).unwrap();
    }
}
