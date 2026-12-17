"""Local bindings and fixed ArcPy operations. Paths never come from the LLM."""
import csv
import datetime
import hashlib
import html
import json
import math
import os
from pathlib import Path
import secrets
from dataclasses import dataclass

from plans import parse_plan, Plan
from local_map import create_local_map

COLORS = {"jade": [22, 124, 108], "clay": [190, 89, 44], "blue": [48, 85, 163]}


def local(path, folder):
    if not os.fspath(path):
        raise ValueError("请选择输入和输出位置。")
    p = Path(path)
    if (not p.is_absolute() or str(p).startswith(("\\\\", "//")) or ".." in p.parts
            or ":" in str(p)[len(p.anchor):] or not (p.is_dir() if folder else p.is_file())):
        raise ValueError("请用选择器指定存在的本机目录或文件。")
    if os.name == "nt":
        import ctypes
        if ctypes.windll.kernel32.GetDriveTypeW(str(p.anchor)) not in (2, 3):
            raise ValueError("请选择本机磁盘。")
    for part in (p, *p.parents):
        if part.is_symlink() or getattr(part.lstat(), "st_file_attributes", 0) & 0x400:
            raise ValueError("路径中不允许符号链接或重解析点。")
    return p.resolve(strict=True)


def identity(path):
    st = path.stat()
    return (str(path), st.st_dev, st.st_ino)


def digest(path):
    sha = hashlib.sha256()
    with path.open("rb") as fp:
        for block in iter(lambda: fp.read(1024 * 1024), b""):
            sha.update(block)
    return sha.hexdigest()


def source_files(path):
    if path.is_dir():
        for file in sorted(path.rglob("*")):
            local(file, file.is_dir())
            if file.is_file() and not file.name.lower().endswith(".lock"):
                yield file
    else:
        yield path
        if path.suffix.lower() == ".shp":
            for ext in (".shx", ".dbf", ".prj", ".cpg", ".sbn", ".sbx"):
                candidate = path.with_suffix(ext)
                if candidate.exists():
                    yield local(candidate, False)
        if path.suffix.lower() in (".tif", ".tiff"):
            for candidate in (path.with_suffix(".tfw"), path.with_suffix(".tifw"), path.with_suffix(".prj"),
                              Path(str(path) + ".aux.xml"), Path(str(path) + ".ovr"),
                              Path(str(path) + ".vat.cpg"), Path(str(path) + ".vat.dbf")):
                if candidate.exists():
                    yield local(candidate, False)


def fingerprint(path):
    if path is None:
        return "demo-v1"
    path = local(path, path.is_dir())
    parts = [(str(file.relative_to(path.parent)), file.stat().st_size, digest(file)) for file in source_files(path)]
    if not parts:
        raise ValueError("选择的数据为空。")
    return hashlib.sha256(json.dumps(parts).encode()).hexdigest()


@dataclass(frozen=True)
class Ticket:
    plan: Plan
    source: Path | None
    member: str
    parent: Path
    parent_id: tuple
    source_hash: str
    job: str

    @property
    def output(self):
        return self.parent / self.job

    def summary(self):
        src = (str(self.source) if self.source else "程序自建示例，无真实数据")
        if self.member:
            src += "  /  " + self.member
        note = ("只导出指定布局，不改写原工程。请确认信任其数据源及外部连接。"
                if self.plan.kind == "layout" else "不覆盖原文件。新工程保留数据副本和配套文件，分享前请检查。")
        return self.plan.describe() + "\n\n输入  " + src + "\n新建  " + str(self.output) + "\n\n" + note


def preview(kind, raw, source, member, output, *, expected_hash=None):
    plan = parse_plan(kind, raw)
    parent = local(output, True)
    if any(x.suffix.lower() == ".gdb" for x in [parent, *parent.parents]):
        raise ValueError("输出根目录不能在 GDB 内。")
    if kind == "demo":
        path = None
        if source or member:
            raise ValueError("演示模式不接受已有输入。")
    else:
        path = local(source, kind == "vector" and Path(source).suffix.lower() == ".gdb")
        suffix = path.suffix.lower()
        if suffix not in {"vector": (".shp", ".gdb"), "raster": (".tif", ".tiff"), "layout": (".aprx",)}[kind]:
            raise ValueError("源文件与数据类型不匹配。")
        if suffix == ".gdb":
            if not member or len(member) > 260 or not all(
                    part.isidentifier() for part in member.split("/")) or member.count("/") > 1:
                raise ValueError("请填入要素类名，或使用 要素数据集/要素类。")
        elif kind == "layout":
            if len(member) > 128 or not member.strip():
                raise ValueError("请填写要导出的完整布局名称。")
        elif member:
            raise ValueError("仅 GDB 和 APRX 需要子项名称。")
    name = datetime.datetime.now().strftime("GIS_%Y%m%d_%H%M%S_") + secrets.token_hex(4)
    # On the worker side execute() checks the expected value before any write.
    source_hash = fingerprint(path) if expected_hash is None else expected_hash
    return Ticket(plan, path, member, parent, identity(parent), source_hash, name)


def demo_features(a, db):
    fc = a.management.CreateFeatureclass(str(db), "Samples", "POLYGON",
                                         spatial_reference=a.SpatialReference(3857))[0]
    a.management.AddField(fc, "BlockID", "LONG")
    with a.da.InsertCursor(fc, ["SHAPE@", "BlockID"]) as writer:
        for i, (col, row) in enumerate([(0, 1), (1, 1), (1, 2), (2, 2), (2, 0), (3, 0), (3, 1), (4, 2), (4, 1)]):
            x, y = col * 1200 + 105 * row, row * 1100
            points = [(x, y), (x+60, y+800), (x+720, y+900), (x+985, y+400), (x+890, y+15)]
            writer.insertRow([a.Polygon(a.Array([a.Point(*p) for p in points]), a.SpatialReference(3857)), i+1])
    return str(fc)


def snapshot(a, ticket):
    """Copy selected data or run just the requested operation, returning a local map input."""
    plan, path, root = ticket.plan, ticket.source, ticket.output
    if plan.kind == "raster":
        raster = a.Raster(str(path))
        if (min(raster.width, raster.height) < 1 or not raster.spatialReference
                or raster.spatialReference.name in ("", "Unknown")):
            raise ValueError("栅格缺少有效的尺寸或空间参考。")
        dest = root / "raster.tif"
        a.management.CopyRaster(str(path), str(dest))
        copied = a.Raster(str(dest))
        for attr in ("width", "height", "bandCount"):
            if getattr(copied, attr) != getattr(raster, attr):
                raise ValueError("输出栅格尺寸或波段数变化。")
        return str(dest), {"width": copied.width, "height": copied.height, "bands": copied.bandCount}
    db = root / "data.gdb"
    a.management.CreateFileGDB(str(root), db.name)
    src = (demo_features(a, db) if path is None else
           str(path / ticket.member) if ticket.member else str(path))
    if not a.Exists(src):
        raise ValueError("找不到指定要素类，请核对名称和数据集层次。")
    d = a.Describe(src)
    if getattr(d, "shapeType", None) not in ("Point", "Multipoint", "Polyline", "Polygon"):
        raise ValueError("仅支持点、多点、线和面要素类。")
    if d.spatialReference.name in ("", "Unknown") or int(a.management.GetCount(src)[0]) == 0:
        raise ValueError("要素类为空或空间参考未知。")
    dest = str(db / "Result")
    if plan.action == "buffer":
        a.analysis.Buffer(src, dest, f"{plan.meters} Meters", dissolve_option="NONE", method="GEODESIC")
    elif path is not None:
        a.management.CopyFeatures(src, dest)
    else:
        dest = src
    total = int(a.management.GetCount(dest)[0])
    if total < 1 or (plan.action == "map" and total != int(a.management.GetCount(src)[0])):
        raise ValueError("要素数量核验失败。")
    return dest, {"features": total, "geometry": a.Describe(dest).shapeType}


def rect(a, x, y, width, height):
    return a.Polygon(a.Array([a.Point(x, y), a.Point(x+width, y), a.Point(x+width, y+height), a.Point(x, y+height)]))


def map_layout(a, ticket, dataset, facts):
    root, plan = ticket.output, ticket.plan
    if not hasattr(a.mp, "CreateArcGISProject"):
        raise ValueError("请使用支持创建新工程的 ArcGIS Pro 3.7 环境。")
    options = {} if plan.kind == "raster" else {"default_database": str(root / "data.gdb")}
    a.mp.CreateArcGISProject(str(root), "map", create_parent_folder=False, **options)
    project = a.mp.ArcGISProject(str(root / "map.aprx"))
    m = create_local_map(project, "Result")
    sr = a.Describe(dataset).spatialReference
    m.spatialReference = sr
    facts["crs"] = sr.name
    layer = m.addDataFromPath(dataset)
    layer.name = (f"{plan.meters} 米缓冲区" if plan.action == "buffer" else
                  "栅格" if plan.kind == "raster" else "要素")
    accent = COLORS[plan.theme]
    if plan.kind != "raster":
        sym = layer.symbology
        sym.updateRenderer("SimpleRenderer")
        sym.renderer.symbol.color = {"RGB": accent + [100]}
        if facts["geometry"] == "Polygon":
            sym.renderer.symbol.outlineColor = {"RGB": [249, 251, 254, 100]}
            sym.renderer.symbol.outlineWidth = 0.7
        layer.symbology = sym
    layout = project.createLayout(29.7, 21, "CENTIMETER", "Map")
    def text(name, value, box, size, tinted=False):
        label = project.createTextElement(layout, rect(a, *box), "POLYGON", html.escape(str(value)),
                                           size, "Microsoft YaHei", name=name)
        label.setAnchor("BOTTOM_LEFT_CORNER")
        if tinted:
            definition = label.getDefinition("V3")
            color = a.cim.CreateCIMObjectFromClassName("CIMRGBColor", "V3")
            color.values = accent + [100]
            for fill in definition.graphic.symbol.symbol.symbol.symbolLayers:
                if hasattr(fill, "color"):
                    fill.color = color
            label.setDefinition(definition)
        return label

    text("title", plan.title, (1.2, 18.45, 26.9, 1.55), 21, True)
    frame = layout.createMapFrame(rect(a, 1.2, 2.4, 20.7, 15.5), m, "map_frame")
    frame.setAnchor("BOTTOM_LEFT_CORNER")
    extent = frame.getLayerExtent(layer, False, True)
    if not all(math.isfinite(x) for x in (extent.XMin, extent.XMax, extent.YMin, extent.YMax)):
        raise ValueError("数据缺少可显示的空间范围。")
    if extent.width == 0 or extent.height == 0:
        pad = max(extent.width, extent.height) * 0.05 or (0.002 if sr.type == "Geographic" else 100)
        extent = a.Extent(extent.XMin-pad, extent.YMin-pad, extent.XMax+pad, extent.YMax+pad)
    frame.camera.setExtent(extent)
    frame.camera.scale *= 1.13
    m.defaultCamera = frame.camera
    layout.createMapSurroundElement(a.Point(26.7, 15.55), "NORTH_ARROW", frame, name="north")
    legend = layout.createMapSurroundElement(rect(a, 22.65, 9.25, 5.8, 4.9), "LEGEND", frame, name="legend")
    legend.title = "图例"
    if "features" in facts:
        text("count", f"要素数   {facts['features']:,}", (22.65, 7.6, 5.8, 1.0), 12, True)
    else:
        text("pixels", f"{facts['width']} × {facts['height']} px", (22.65, 7.6, 5.8, 1.0), 11, True)
    text("coordinate", str(sr.name).replace("_", " "), (22.65, 4.3, 5.65, 2.7), 9)
    text("note", "合成示例   /   仅用于流程演示" if plan.kind == "demo" else "工作图   /   请核对数据及坐标系",
         (1.2, 0.65, 17, 1.0), 10, True)
    text("scale", f"1 : {frame.camera.scale:,.0f}   (A4)", (22.65, 2.55, 5.9, 1.1), 10)
    if any(e.isOverflowing for e in layout.listElements("TEXT_ELEMENT")) or getattr(legend, "isOverflowing", False):
        raise ValueError("标题或图例溢出，请缩短标题或检查图层。")
    project.save()
    return project, layout


def export(a, ticket, notify):
    plan, root = ticket.plan, ticket.output
    if plan.kind == "layout":
        project = a.mp.ArcGISProject(str(ticket.source))
        matches = [x for x in project.listLayouts() if x.name == ticket.member]
        if len(matches) != 1:
            raise ValueError("工程内找不到唯一同名布局。请填写完整布局名称。")
        layout = matches[0]
        if any(frame.map and frame.map.listBrokenDataSources() for frame in layout.listElements("MAPFRAME_ELEMENT")):
            raise ValueError("原布局有失效数据源。未改写原工程。")
    else:
        notify("正在生成本地数据副本和摘要…")
        dataset, facts = snapshot(a, ticket)
        notify("正在创建可编辑地图和 A4 布局…")
        project, layout = map_layout(a, ticket, dataset, facts)
        if "csv" in plan.outputs:
            with (root / "summary.csv").open("x", encoding="utf-8-sig", newline="") as stream:
                writer = csv.writer(stream)
                writer.writerow(["metric", "value"])
                for key, val in facts.items():
                    text = str(val)
                    writer.writerow([key, "'" + text if text.lstrip().startswith(("=", "+", "-", "@")) else text])
    if "png" in plan.outputs:
        notify("正在生成 PNG…")
        layout.exportToPNG(str(root / "map.png"), resolution=plan.dpi)
    if "pdf" in plan.outputs:
        notify("正在生成 PDF…")
        layout.exportToPDF(str(root / "map.pdf"), resolution=plan.dpi)


NAMES = {"gdb": "data.gdb", "aprx": "map.aprx", "csv": "summary.csv",
         "png": "map.png", "tif": "raster.tif", "pdf": "map.pdf"}


def verify(a, ticket):
    root = ticket.output
    if "aprx" in ticket.plan.outputs:
        reopened = a.mp.ArcGISProject(str(root / "map.aprx"))
        if len(reopened.listLayouts("Map")) != 1 or len(reopened.listMaps("Result")) != 1:
            raise ValueError("重开工程后未找到唯一的成果地图和布局。")
        m = reopened.listMaps("Result")[0]
        layers = m.listLayers()
        if len(layers) != 1 or m.listBrokenDataSources() or not Path(layers[0].dataSource).resolve().is_relative_to(root):
            raise ValueError("重开工程后发现数据引用无效或指向成果目录之外。")
    checks = {}
    for extension in ticket.plan.outputs:
        output = root / NAMES[extension]
        if extension == "gdb":
            if not a.Exists(str(output)):
                raise ValueError("无法重开 GDB。")
        elif not output.is_file() or not output.stat().st_size:
            raise ValueError("未生成非空的 " + extension.upper())
        if extension in ("pdf", "png"):
            with output.open("rb") as f:
                if not f.read(8).startswith(b"%PDF-" if extension == "pdf" else b"\x89PNG\r\n\x1a\n"):
                    raise ValueError("导出文件格式核验失败。")
        checks[output.name] = fingerprint(output)
    return checks


def execute(ticket, confirmed, notify=lambda _: None):
    if confirmed is not True:
        raise ValueError("需要核对方案后单次确认。")
    if parse_plan(ticket.plan.kind, ticket.plan.wire()) != ticket.plan:
        raise ValueError("方案校验失败。")
    if identity(local(ticket.parent, True)) != ticket.parent_id:
        raise ValueError("输出目录变化，请重新预览。")
    if ticket.source:
        local(ticket.source, ticket.source.suffix.lower() == ".gdb")
    if fingerprint(ticket.source) != ticket.source_hash:
        raise ValueError("输入已变化，请重新预览。")
    if ticket.output.exists():
        raise FileExistsError("同名输出已存在。")
    notify("正在载入本机 ArcGIS Pro 与 ArcPy…")
    import arcpy
    root = ticket.output
    root.mkdir(exist_ok=False)
    with arcpy.EnvManager(overwriteOutput=False, addOutputsToMap=False, scratchWorkspace=str(root)):
        export(arcpy, ticket, notify)
        notify("正在重开成果、核对数据源与文件指纹…")
        checks = verify(arcpy, ticket)
    if fingerprint(ticket.source) != ticket.source_hash:
        raise ValueError("运行期间输入有变化，未签发完成清单。")
    record = {"status": "verified", "arcgis": arcpy.GetInstallInfo()["Version"], "job": ticket.job,
              "kind": ticket.plan.kind, "plan": json.loads(ticket.plan.wire()),
              "sourceFingerprint": ticket.source_hash, "outputFingerprints": checks, "humanReviewed": False}
    with (root / "verified.json").open("x", encoding="utf-8") as fp:
        json.dump(record, fp, ensure_ascii=False, indent=2)
    return root
