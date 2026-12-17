use arcgis_pro_agent_desktop_lib::project_library::{self, Library};
use std::{fs, path::PathBuf};
struct Fixture {
    _temp: tempfile::TempDir,
    lib: Library,
    source: PathBuf,
    delivery: PathBuf,
}
impl Fixture {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source");
        let delivery = temp.path().join("delivery");
        fs::create_dir_all(source.join("design/empty")).unwrap();
        fs::create_dir(&delivery).unwrap();
        fs::write(source.join("design/plan.svg"), "<svg>editable</svg>").unwrap();
        fs::write(source.join("map.pdf"), "delivery").unwrap();
        let lib = Library::new(temp.path().join("library"), temp.path().join("backups")).unwrap();
        Self {
            _temp: temp,
            lib,
            source,
            delivery,
        }
    }
}
#[test]
fn staged_import_keeps_originals_and_independent_verified_backup() {
    let f = Fixture::new();
    let p = f.lib.import(&f.source, "Test").unwrap();
    assert_eq!(p.phase, "待确认迁入");
    assert_eq!(p.assets.len(), 2);
    for a in &p.assets {
        assert_eq!(
            fs::read(p.source.join(&a.path)).unwrap(),
            fs::read(p.managed.join(&a.path)).unwrap()
        );
        assert_eq!(
            fs::read(p.source.join(&a.path)).unwrap(),
            fs::read(p.backup.join(&a.path)).unwrap()
        );
    }
    assert!(p.managed.join("design/empty").is_dir());
    assert!(p.backup.join("design/empty").is_dir());
    assert!(
        p.backup
            .parent()
            .unwrap()
            .join("backup-manifest.json")
            .is_file()
    );
    assert!(f.lib.confirm_move(&p.id, p.revision, false).is_err());
    assert!(f.lib.delete_backup(&p.id, p.revision, true).is_err());
}
#[test]
fn migration_and_backup_cleanup_require_separate_confirmations() {
    let f = Fixture::new();
    let p = f.lib.import(&f.source, "Test").unwrap();
    let p = f.lib.confirm_move(&p.id, p.revision, true).unwrap();
    assert!(!p.source.join("map.pdf").exists());
    assert!(p.backup.join("map.pdf").exists());
    assert!(f.lib.delete_backup(&p.id, p.revision, false).is_err());
    let p = f.lib.delete_backup(&p.id, p.revision, true).unwrap();
    assert!(!p.backup_retained);
    assert!(!p.backup.join("map.pdf").exists());
    assert!(p.managed.join("map.pdf").exists());
}
#[test]
fn changing_any_copy_blocks_source_cleanup() {
    for location in ["source", "managed", "backup"] {
        let f = Fixture::new();
        let p = f.lib.import(&f.source, "Test").unwrap();
        let root = match location {
            "source" => &p.source,
            "managed" => &p.managed,
            _ => &p.backup,
        };
        fs::write(root.join("map.pdf"), "changed").unwrap();
        assert!(f.lib.confirm_move(&p.id, p.revision, true).is_err());
        assert!(p.source.join("design/plan.svg").exists());
        assert!(p.source.join("map.pdf").exists());
    }
}
#[test]
fn edited_managed_copy_blocks_baseline_backup_deletion() {
    let f = Fixture::new();
    let p = f.lib.import(&f.source, "Test").unwrap();
    let p = f.lib.confirm_move(&p.id, p.revision, true).unwrap();
    fs::write(p.managed.join("map.pdf"), "revision 2").unwrap();
    assert!(f.lib.delete_backup(&p.id, p.revision, true).is_err());
    assert!(p.backup.join("map.pdf").exists());
}
#[test]
fn metadata_history_stale_revisions_and_source_pairing() {
    let f = Fixture::new();
    let p = f.lib.import(&f.source, "Test").unwrap();
    let svg = p
        .assets
        .iter()
        .find(|a| a.path.ends_with(".svg"))
        .unwrap()
        .path
        .clone();
    let updated = f
        .lib
        .classify(&p.id, p.revision, "map.pdf", "交付文件", Some(svg.clone()))
        .unwrap();
    assert!(
        f.lib
            .classify(&p.id, p.revision, "map.pdf", "其他", None)
            .is_err()
    );
    assert!(
        f.lib
            .classify(
                &p.id,
                updated.revision,
                "map.pdf",
                "交付文件",
                Some("../outside.svg".into())
            )
            .is_err()
    );
    let changed = f
        .lib
        .update(
            &p.id,
            updated.revision,
            "New".into(),
            "制图".into(),
            "tag".into(),
            "method".into(),
            "已完成".into(),
        )
        .unwrap();
    assert_eq!(changed.name, "New");
    assert!(
        f.lib
            .root
            .join(&p.id)
            .join("history")
            .join(format!("{:08}.json", updated.revision))
            .exists()
    );
}
#[test]
fn overlap_traversal_and_locked_project_rejected() {
    let f = Fixture::new();
    assert!(f.lib.import(&f.lib.root, "bad").is_err());
    assert!(Library::new(f.lib.root.clone(), f.lib.root.join("nested")).is_err());
    assert!(f.lib.load("../outside").is_err());
    let p = f.lib.import(&f.source, "Test").unwrap();
    assert!(f.lib.asset_path(&p.id, Some("../map.pdf")).is_err());
    fs::write(f.source.join("project.lock"), "busy").unwrap();
    assert!(f.lib.import(&f.source, "locked").is_err());
}
#[test]
fn export_includes_editable_sources_and_current_files_without_private_paths() {
    let f = Fixture::new();
    let p = f.lib.import(&f.source, "Test").unwrap();
    fs::write(p.managed.join("new.txt"), "new file").unwrap();
    let target = f.lib.export(&p.id, &f.delivery).unwrap();
    assert!(target.join("files/design/plan.svg").is_file());
    assert!(target.join("files/design/empty").is_dir());
    assert_eq!(
        fs::read_to_string(target.join("files/new.txt")).unwrap(),
        "new file"
    );
    let manifest = fs::read_to_string(target.join("project-index.json")).unwrap();
    assert!(!manifest.contains("backupRetained"));
    assert!(!manifest.contains(&p.source.to_string_lossy().replace('\\', "\\\\")));
    assert!(!target.join("backup-manifest.json").exists());
}
#[test]
fn interrupted_import_and_cleanup_can_resume_without_overwriting_changed_files() {
    let f = Fixture::new();
    let mut p = f.lib.import(&f.source, "Test").unwrap();
    p.phase = "迁入中".into();
    f.lib.save(&mut p).unwrap();
    fs::remove_file(p.managed.join("map.pdf")).unwrap();
    let mut p = f.lib.resume_import(&p.id, p.revision).unwrap();
    assert!(p.managed.join("map.pdf").exists());
    p.phase = "清理原位置中".into();
    f.lib.save(&mut p).unwrap();
    fs::remove_file(p.source.join("map.pdf")).unwrap();
    let mut p = f.lib.confirm_move(&p.id, p.revision, true).unwrap();
    p.phase = "删除备份中".into();
    f.lib.save(&mut p).unwrap();
    fs::remove_file(p.backup.join("map.pdf")).unwrap();
    let p = f.lib.delete_backup(&p.id, p.revision, true).unwrap();
    assert!(!p.backup_retained);
}
#[test]
fn interrupted_cleanup_does_not_delete_new_files() {
    let f = Fixture::new();
    let mut p = f.lib.import(&f.source, "Test").unwrap();
    p.phase = "清理原位置中".into();
    f.lib.save(&mut p).unwrap();
    fs::write(p.source.join("new.txt"), "must survive").unwrap();
    assert!(f.lib.confirm_move(&p.id, p.revision, true).is_err());
    assert!(p.source.join("new.txt").exists());
    assert!(p.source.join("map.pdf").exists());
}
#[test]
fn refreshed_index_never_redefines_migration_baseline() {
    let f = Fixture::new();
    let p = f.lib.import(&f.source, "Test").unwrap();
    fs::write(p.managed.join("new.svg"), "editable new").unwrap();
    let p = f.lib.scan(&p.id, p.revision).unwrap();
    assert_eq!(p.assets.len(), 3);
    assert_eq!(p.baseline_assets.len(), 2);
    assert!(f.lib.asset_path(&p.id, Some("new.svg")).unwrap().is_file());
    assert!(f.lib.confirm_move(&p.id, p.revision, true).is_err());
    assert!(p.source.join("map.pdf").is_file());
}

#[test]
fn headless_configuration_and_import_use_desktop_library_contract() {
    let temp = tempfile::tempdir().unwrap();
    let settings = temp.path().join("settings/project-library.json");
    let library_root = temp.path().join("ProjectLibrary");
    let backup_root = temp.path().join("ProjectBackups");
    let source = temp.path().join("source");
    fs::create_dir_all(&source).unwrap();
    fs::write(source.join("layout.svg"), "editable").unwrap();
    fs::write(source.join("map.pdf"), "delivery").unwrap();

    let configured = project_library::configure_at(&settings, library_root, backup_root).unwrap();
    assert_eq!(
        project_library::settings_at(&settings).unwrap().library,
        configured.library
    );
    let library = project_library::library_at(&settings).unwrap();
    let imported = library.import(&source, "Historical map").unwrap();
    let labeled = library
        .update(
            &imported.id,
            imported.revision,
            "Historical map".into(),
            "历史评价".into(),
            "待复核".into(),
            "APRX 和脚本依赖须在 ArcGIS Pro 中核查".into(),
            "归档".into(),
        )
        .unwrap();
    assert_eq!(labeled.phase, "待确认迁入");
    assert_eq!(labeled.category, "历史评价");
    assert!(source.join("map.pdf").is_file());
    assert!(labeled.managed.join("map.pdf").is_file());
    assert!(labeled.backup.join("map.pdf").is_file());
    assert_eq!(library.list().unwrap().len(), 1);
    assert!(
        project_library::configure_at(
            &settings,
            temp.path().join("different"),
            temp.path().join("other"),
        )
        .is_err()
    );
}

#[cfg(windows)]
#[test]
fn occupied_cleanup_persists_phase_and_resumes_only_with_fresh_revision_and_consent() {
    let f = Fixture::new();
    let p = f.lib.import(&f.source, "Test").unwrap();
    let occupied = fs::File::open(p.source.join("map.pdf")).unwrap();

    assert!(f.lib.confirm_move(&p.id, p.revision, true).is_err());
    let interrupted = f.lib.load(&p.id).unwrap();
    assert_eq!(interrupted.phase, "清理原位置中");
    assert_eq!(interrupted.revision, p.revision + 1);
    assert!(interrupted.source.join("map.pdf").is_file());
    for asset in &interrupted.baseline_assets {
        assert!(interrupted.managed.join(&asset.path).is_file());
        assert!(interrupted.backup.join(&asset.path).is_file());
    }
    assert!(f.lib.confirm_move(&p.id, p.revision, true).is_err());
    assert!(
        f.lib
            .confirm_move(&p.id, interrupted.revision, false)
            .is_err()
    );
    assert!(interrupted.source.join("map.pdf").is_file());

    drop(occupied);
    let completed = f
        .lib
        .confirm_move(&p.id, interrupted.revision, true)
        .unwrap();
    assert_eq!(completed.phase, "已迁入");
    assert_eq!(completed.revision, interrupted.revision + 2);
    assert!(!completed.source.join("map.pdf").exists());
    assert!(completed.managed.join("map.pdf").is_file());
    assert!(completed.backup.join("map.pdf").is_file());
    assert!(completed.backup_retained);
}
