"""Local, read-only inspection of a user-selected dataset. No project save or export."""
import json
import os
from pathlib import Path
import sys


def inspect(path, arcpy):
    suffix = path.suffix.lower()
    if suffix == ".aprx":
        project = arcpy.mp.ArcGISProject(str(path))
        maps = project.listMaps()
        broken = sum(len(item.listBrokenDataSources()) for item in maps)
        return f"APRX · {len(maps)} 张地图 · {broken} 个失效数据源"
    if suffix == ".gdb":
        if not arcpy.Exists(str(path)) or arcpy.Describe(str(path)).workspaceType != "LocalDatabase":
            raise ValueError()
        count = 0
        for directory, _, names in arcpy.da.Walk(str(path), datatype=["FeatureClass", "Table"]):
            for name in names:
                if not arcpy.ListFields(os.path.join(directory, name)):
                    raise ValueError()
                count += 1
        return f"文件 GDB · 可读取字段的要素类和表共 {count} 个"
    if suffix in (".tif", ".tiff"):
        raster = arcpy.Raster(str(path))
        if raster.width < 1 or raster.height < 1:
            raise ValueError()
        sr = getattr(raster.spatialReference, "name", None)
        crs = "可识别" if sr and sr.lower() != "unknown" else "未知，请核对"
        return f"TIFF · {raster.width} × {raster.height} 像元 · 空间参考{crs}"
    raise ValueError()


if __name__ == "__main__":
    try:
        import arcpy
        chosen = Path(json.loads(sys.stdin.buffer.readline().decode("utf8")))
        text = inspect(chosen, arcpy)
    except ImportError:
        text = "未能加载 ArcPy，请核对 ArcGIS Pro 与 Python 环境。"
    except Exception:
        text = "未能核验，请检查格式、访问权限、数据锁与 ArcGIS 授权。"
    print("GIS_RESULT=" + json.dumps(text, ensure_ascii=True))

