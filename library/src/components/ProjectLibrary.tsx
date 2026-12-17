import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./projectLibrary.css";

export type Asset = { path: string; size: number; sha256: string; role: string; editableSource: string | null };
export type Project = {
  schemaVersion: number; id: string; revision: number; name: string; category: string; tags: string; notes: string;
  status: string; phase: string; createdAt: string; updatedAt: string; source: string; managed: string; backup: string;
  backupRetained: boolean; assets: Asset[];
};
type Settings = { library: string | null; backup: string | null };
type CustodyKind = "move" | "backup" | "export";
type CustodyConfirmation = Readonly<Pick<Project, "id" | "revision" | "name" | "source" | "managed" | "backup" | "phase" | "backupRetained"> & {
  kind: CustodyKind; assetCount: number; totalBytes: number;
}>;
function matchesConfirmation(project: Project | undefined, request: CustodyConfirmation): boolean {
  return !!project && project.id === request.id && project.revision === request.revision
    && project.name === request.name && project.source === request.source && project.managed === request.managed
    && project.backup === request.backup && project.phase === request.phase && project.backupRetained === request.backupRetained;
}
const roles = ["全部资料", "设计与说明", "原始资料", "参数与代码", "可编辑成果", "交付文件", "其他"];
const size = (n: number) => n >= 1024 ** 3 ? `${(n / 1024 ** 3).toFixed(2)} GB` : n >= 1024 ** 2 ? `${(n / 1024 ** 2).toFixed(1)} MB` : `${(n / 1024).toFixed(1)} KB`;

export function ProjectLibrary() {
  const [settings, setSettings] = useState<Settings>({ library: null, backup: null });
  const [projects, setProjects] = useState<Project[]>([]);
  const [selected, setSelected] = useState<string>();
  const [query, setQuery] = useState("");
  const [category, setCategory] = useState("全部项目");
  const [role, setRole] = useState("全部资料");
  const [fileQuery, setFileQuery] = useState("");
  const [draft, setDraft] = useState<Project>();
  const [busy, setBusy] = useState("");
  const [message, setMessage] = useState("");
  const uiBusy = !!busy;
  const [confirmation, setConfirmation] = useState<CustodyConfirmation>();
  const [acknowledged, setAcknowledged] = useState(false);
  const [confirmName, setConfirmName] = useState("");
  const [assetEdit, setAssetEdit] = useState<Asset>();
  const current = projects.find(p => p.id === selected);
  const dirty = !!current && !!draft && ["name", "category", "tags", "notes", "status"].some(k => current[k as keyof Project] !== draft[k as keyof Project]);

  async function refresh() {
    const config = await invoke<Settings>("library_settings"); setSettings(config);
    if (config.library && config.backup) {
      const items = await invoke<Project[]>("library_list"); setProjects(items);
      setSelected(old => items.some(p => p.id === old) ? old : items[0]?.id);
    }
  }
  useEffect(() => { void refresh().catch(e => setMessage(String(e))); }, []);
  useEffect(() => { setDraft(current ? structuredClone(current) : undefined); setAssetEdit(undefined); }, [current]);
  useEffect(() => {
    if (confirmation && !matchesConfirmation(current, confirmation)) {
      setConfirmation(undefined); setAcknowledged(false); setConfirmName("");
      setMessage("项目或存放位置已变化，请重新核对后确认。");
    }
  }, [current, confirmation]);

  function accept(p: Project) { setProjects(old => [p, ...old.filter(x => x.id !== p.id)]); setSelected(p.id); }
  async function action(label: string, operation: () => Promise<void>) {
    setBusy(label); setMessage("");
    try { await operation(); }
    catch (e) { setMessage(String(e)); if (!dirty) { try { await refresh(); } catch { /* keep the original operation error */ } } }
    finally { setBusy(""); }
  }
  function inspectGis(database: boolean) {
    return action("选择成果并启动 ArcPy，检查期间请保留窗口…", async () => {
      const result = await invoke<string | null>("inspect_gis", { database });
      setMessage(result ?? "已取消检查");
    });
  }
  async function configure(kind: "library" | "backup") {
    if (dirty) { setMessage("请先保存项目说明，再选择存放位置。"); return; }
    await action("选择存放位置", async () => {
      const config = await invoke<Settings>("library_configure", { kind });
      if (config.library === settings.library && config.backup === settings.backup) return;
      setSettings(config); await refresh();
    });
  }
  async function importProject() {
    if (dirty) { setMessage("请先保存当前项目说明，再迁入其他项目。"); return; }
    await action("正在备份、复制和逐文件核验，大项目可能需要较长时间；请不要关闭窗口", async () => {
      const p = await invoke<Project | null>("library_import");
      if (p) { accept(p); setMessage("备份与库内副本已核验。原位置尚未清理，请先打开库内项目检查数据引用。"); }
    });
  }
  async function save() {
    if (!draft) return;
    await action("保存项目说明", async () => {
      const { id, revision, name, category, tags, notes, status } = draft;
      accept(await invoke<Project>("library_update", { edit: { id, revision, name, category, tags, notes, status } }));
      setMessage("项目说明已保存，上一版记录已保留。");
    });
  }
  async function open(path: string | null, reveal = false) {
    if (!current) return;
    await action("打开库内资料", () => invoke("library_open", { id: current.id, path, reveal }));
  }
  function confirm(kind: CustodyKind) {
    if (!current || uiBusy || dirty) return;
    setAcknowledged(false); setConfirmName("");
    setConfirmation({
      kind, id: current.id, revision: current.revision, name: current.name,
      source: current.source, managed: current.managed, backup: current.backup,
      phase: current.phase, backupRetained: current.backupRetained,
      assetCount: current.assets.length, totalBytes: current.assets.reduce((sum, asset) => sum + asset.size, 0),
    });
  }
  async function performConfirmation() {
    if (!confirmation) return;
    if (!matchesConfirmation(current, confirmation)) {
      setConfirmation(undefined); setAcknowledged(false); setConfirmName("");
      setMessage("项目或存放位置已变化，请重新核对后确认。"); return;
    }
    if (uiBusy || dirty || !acknowledged || (confirmation.kind !== "export" && confirmName !== confirmation.name)) return;
    const request = confirmation; const kind = request.kind;
    setConfirmation(undefined); setAcknowledged(false); setConfirmName("");
    await action(kind === "export" ? "正在生成完整项目交付包" : "正在重新核验并处理文件", async () => {
      if (kind === "export") {
        const path = await invoke<string | null>("library_export", { id: request.id });
        if (path) setMessage(`完整项目包已保存：${path}。请在接收环境核对外部数据引用。`);
      } else {
        accept(await invoke<Project>(kind === "move" ? "library_confirm_move" : "library_delete_backup", {
          id: request.id, revision: request.revision, ...(kind === "move" ? { reviewed: true } : { confirmed: true }),
        }));
        setMessage(kind === "move" ? "迁入完成，原位置的已核验文件已清理；独立备份仍保留。" : "该项目的已核验备份已删除，库内项目保留。");
      }
    });
  }
  const visible = projects.filter(p => (category === "全部项目" || p.category === category) && `${p.name} ${p.category} ${p.tags} ${p.notes}`.toLowerCase().includes(query.toLowerCase()));
  const assets = current?.assets.filter(a => (role === "全部资料" || a.role === role) && a.path.toLowerCase().includes(fileQuery.toLowerCase())) ?? [];

  return <main className="project-library">
    <header className="library-header"><div><p className="library-kicker">LOCAL PROJECT WORKSPACE</p><h1>项目资料库</h1><p>保存设计、整理资料、重新打开项目，保留可编辑的成果。</p></div>
      <span className="edition">非商业版 · 本地运行</span></header>
    <section className="library-storage gis-check" aria-label="已有成果核验">
      <div><strong>检查已有 ArcGIS 成果</strong><span>无需迁入。仅读取所选成果，需 ArcGIS Pro 3.7。请仅选择可信资料，工程可能引用外部数据源。</span></div>
      <button disabled={uiBusy || dirty} onClick={() => void inspectGis(false)}>检查 APRX 或 TIFF</button>
      <button disabled={uiBusy || dirty} onClick={() => void inspectGis(true)}>检查文件 GDB</button>
    </section>
    <section className="library-storage" aria-label="项目与备份位置">
      <div><strong>项目库</strong><span>{settings.library || "尚未设置"}</span><button onClick={() => void configure("library")} disabled={uiBusy || dirty}>选择项目库位置</button></div>
      <div><strong>独立备份</strong><span>{settings.backup || "尚未设置"}</span><button onClick={() => void configure("backup")} disabled={uiBusy || dirty}>选择备份位置</button></div>
      <p>数据存放在程序目录之外。迁入前先备份，核验后再确认清理原位置；删除备份需要另一次明确确认。资料整理无需登录或连接模型。</p>
    </section>
    <div className="library-notice" role="status" aria-live="polite">{busy || message || "请选择一个项目，或迁入已有项目文件夹。"}</div>
    <div className="library-layout">
      <aside className="library-projects" aria-label="项目列表">
        <button className="library-primary" disabled={uiBusy || !settings.library || !settings.backup} onClick={() => void importProject()}>＋ 选择项目，先备份再迁入</button>
        <label>搜索项目<input value={query} onChange={e => setQuery(e.target.value)} placeholder="名称、分类、标签或设计说明" /></label>
        <label>项目分类<select value={category} onChange={e => setCategory(e.target.value)}><option>全部项目</option>{[...new Set(projects.map(p => p.category))].map(c => <option key={c}>{c}</option>)}</select></label>
        <button disabled={uiBusy || dirty} onClick={() => void action("刷新项目列表", refresh)}>刷新</button>
        <div className="library-project-list">{visible.map(p => <button key={p.id} className={`library-project ${selected === p.id ? "selected" : ""}`} disabled={uiBusy}
          onClick={() => { if (dirty) setMessage("请先保存当前项目说明，再切换项目。"); else { setSelected(p.id); setRole("全部资料"); setFileQuery(""); } }}>
          <strong>{p.name}</strong><span>{p.category} · {p.status}</span><small>{p.assets.length} 个文件 · {p.phase}</small></button>)}
          {!visible.length && <p className="library-empty">还没有匹配的项目。迁入会保留原目录，直到你确认。</p>}</div>
      </aside>
      <section className="library-detail" aria-label="项目详情">
        {current && draft ? <>
          <div className="library-title"><div><h2>{current.name}</h2><p>{current.assets.length} 个文件 · {size(current.assets.reduce((sum, a) => sum + a.size, 0))} · {current.phase}</p></div>
            <button disabled={uiBusy} onClick={() => void open(null)}>打开库内项目文件夹</button></div>
          <fieldset disabled={uiBusy} className="library-overview"><h3>项目设计与说明</h3><div className="library-fields">
            <label>项目名称<input value={draft.name} onChange={e => setDraft({ ...draft, name: e.target.value })} /></label>
            <label>分类<input value={draft.category} placeholder="如：地图编制、文献汇报" onChange={e => setDraft({ ...draft, category: e.target.value })} /></label>
            <label>标签<input value={draft.tags} placeholder="如：样区、规划、V3" onChange={e => setDraft({ ...draft, tags: e.target.value })} /></label>
            <label>状态<select value={draft.status} onChange={e => setDraft({ ...draft, status: e.target.value })}>{["进行中", "已完成", "归档"].map(s => <option key={s}>{s}</option>)}</select></label></div>
            <label>设计、依据和后续说明<textarea rows={5} value={draft.notes} placeholder="记录项目目的、采用的方法、关键决定和待办，方便下次接续。" onChange={e => setDraft({ ...draft, notes: e.target.value })} /></label>
            <button className="library-primary" disabled={uiBusy || !dirty} onClick={() => void save()}>保存项目说明</button></fieldset>
          <section className="library-resources"><h3>资料与成果</h3><button disabled={uiBusy || dirty || !["待确认迁入", "已迁入"].includes(current.phase)} onClick={() => void action("刷新库内文件清单", async () => accept(await invoke<Project>("library_scan", { id: current.id, revision: current.revision })))}>刷新文件清单</button><p>PDF 是交付副本之一。可编辑成果请保留 APRX/PAGX、SVG、Word、Excel 或 PPTX 等源文件。</p>
            <div className="library-resource-filters"><label>资料分类<select value={role} onChange={e => setRole(e.target.value)}>{roles.map(r => <option key={r}>{r}</option>)}</select></label>
              <label>查找文件<input value={fileQuery} onChange={e => setFileQuery(e.target.value)} placeholder="输入文件名或子目录" /></label></div>
            <div className="library-table-wrap"><table><thead><tr><th>文件</th><th>分类</th><th>可编辑源文件</th><th>操作</th></tr></thead><tbody>{assets.slice(0, 300).map(a => <tr key={a.path}>
              <td title={a.path}>{a.path}<small>{size(a.size)}</small></td><td>{a.role}</td><td>{a.editableSource || (a.role === "交付文件" ? "尚未关联" : "—")}</td>
              <td><button disabled={uiBusy} onClick={() => void open(a.path)}>打开</button><button disabled={uiBusy || dirty} onClick={() => setAssetEdit({ ...a })}>分类/关联</button></td></tr>)}</tbody></table></div>
            <p>{assets.length > 300 ? `匹配 ${assets.length} 个文件，当前显示前 300 个；可继续搜索缩小范围。` : `共 ${assets.length} 个匹配文件。`}脚本与未知文件类型只打开所在目录，不自动执行。</p>
          </section>
          <section className="library-custody"><h3>迁入、备份与交付</h3><dl><dt>原位置</dt><dd>{current.source}</dd><dt>库内位置</dt><dd>{current.managed}</dd><dt>独立备份</dt><dd>{current.backupRetained ? current.backup : "已确认删除"}</dd></dl>
            <p>迁入不自动修复 APRX、QGIS 或 Office 的外部引用。先打开库内项目核对，再清理原位置。中断或核验失败的副本保留，不自动删除。</p>
            <div className="library-actions">{["备份中", "迁入中"].includes(current.phase) && <button disabled={uiBusy || dirty} onClick={() => void action("重新核验并继续迁入", async () => accept(await invoke<Project>("library_resume", { id: current.id, revision: current.revision })))}>继续未完成的迁入</button>}<button disabled={uiBusy || dirty || !["待确认迁入", "清理原位置中"].includes(current.phase)} onClick={() => confirm("move")}>确认迁入，清理原位置</button>
              <button disabled={uiBusy || dirty || !["已迁入", "删除备份中"].includes(current.phase) || !current.backupRetained} onClick={() => confirm("backup")}>确认后删除备份</button>
              <button disabled={uiBusy || dirty || !["已迁入", "待确认迁入"].includes(current.phase)} onClick={() => confirm("export")}>生成完整项目交付包</button></div></section>
        </> : <div className="library-welcome"><span aria-hidden="true">▤</span><h2>把项目保存成下一次能接着用的资料</h2><p>先设置项目库和独立备份位置，再选择一个已有项目文件夹。原始资料、设计说明、参数和可编辑成果一起保留。</p><p>第一版专注储存、分类与打开，暂不提供计算结果差异比较。</p></div>}
      </section>
    </div>
    {confirmation && <div className="library-modal-overlay"><section role="dialog" aria-modal="true" aria-labelledby="custody-title" className="library-modal"><h2 id="custody-title">{confirmation.kind === "move" ? "确认迁入并清理原位置" : confirmation.kind === "backup" ? "确认删除独立备份" : "生成完整项目交付包"}</h2>
      <p>项目：{confirmation.name} · {confirmation.assetCount} 个文件 · {size(confirmation.totalBytes)}</p>
      <p>{confirmation.kind === "move" ? `将重新核验三个位置，随后删除原位置清单中的文件：${confirmation.source}。独立备份继续保留。` : confirmation.kind === "backup" ? `将核验库内文件和原备份一致，随后删除备份文件：${confirmation.backup}。若库内内容已经变化，会停止清理。` : "将复制项目目录内的全部文件，包含原始资料、可编辑源文件和交付副本。不会复制迁移备份，也不会上传；目录外依赖尚需核对。"}</p>
      <p>原位置：{confirmation.source}</p><p>库内位置：{confirmation.managed}</p><p>独立备份：{confirmation.backup}</p>
      <label className="library-check"><input type="checkbox" checked={acknowledged} onChange={e => setAcknowledged(e.target.checked)} />{confirmation.kind === "move" ? "我已打开库内项目，确认文件和数据引用可用" : confirmation.kind === "backup" ? "我确认不再需要这份独立备份" : "我确认本次交付包可以包含项目内的全部资料"}</label>
      {confirmation.kind !== "export" && <label>输入项目名称确认<input value={confirmName} onChange={e => setConfirmName(e.target.value)} /></label>}
      <div className="library-actions"><button onClick={() => { setConfirmation(undefined); setAcknowledged(false); setConfirmName(""); }}>取消</button><button className="library-primary" disabled={uiBusy || dirty || !matchesConfirmation(current, confirmation) || !acknowledged || (confirmation.kind !== "export" && confirmName !== confirmation.name)} onClick={() => void performConfirmation()}>确认执行</button></div>
    </section></div>}
    {assetEdit && current && <div className="library-modal-overlay"><section role="dialog" aria-modal="true" aria-labelledby="asset-title" className="library-modal"><h2 id="asset-title">资料分类与源文件关联</h2><p>{assetEdit.path}</p>
      <label>分类<select value={assetEdit.role} onChange={e => setAssetEdit({ ...assetEdit, role: e.target.value, editableSource: null })}>{roles.slice(1).map(r => <option key={r}>{r}</option>)}</select></label>
      <label>对应可编辑源文件<select value={assetEdit.editableSource || ""} onChange={e => setAssetEdit({ ...assetEdit, editableSource: e.target.value || null })}><option value="">不关联</option>{current.assets.filter(a => a.role === "可编辑成果" && a.path !== assetEdit.path).map(a => <option key={a.path}>{a.path}</option>)}</select></label>
      <div className="library-actions"><button onClick={() => setAssetEdit(undefined)}>取消</button><button onClick={() => {
        const asset = assetEdit; setAssetEdit(undefined);
        void action("保存资源分类", async () => accept(await invoke<Project>("library_classify", { id: current.id, revision: current.revision, path: asset.path, role: asset.role, editableSource: asset.editableSource })));
      }}>保存分类</button></div></section></div>}
  </main>;
}
