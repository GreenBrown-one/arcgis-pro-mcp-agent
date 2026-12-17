"""Short-lived ArcPy process. Never receive prompts, credentials or model-supplied paths."""
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from engine import preview, execute

PREFIX = "GIS_OUTPUT "


def send(**values):
    print(PREFIX + json.dumps(values), flush=True)


def main(stream):
    payload = json.loads(stream.readline(65536))
    if payload.get("confirmed") is not True:
        raise ValueError("需在本机核对并确认。")
    ticket = preview(payload["kind"], payload["plan"], payload["source"], payload["member"],
                     payload["parent"], expected_hash=payload["digest"])
    if list(ticket.parent_id) != payload["parentId"]:
        raise ValueError("输入文件或输出目录发生变化，请重新预览。")
    from dataclasses import replace
    import re
    if not re.fullmatch(r"GIS_\d{8}_\d{6}_[0-9a-f]{8}", payload["job"]):
        raise ValueError("任务编号无效。")
    ticket = replace(ticket, job=payload["job"])
    execute(ticket, True, lambda line: send(progress=line))
    send(done=True)


if __name__ == "__main__":
    try:
        main(sys.stdin.buffer)
    except (ValueError, FileExistsError, ModuleNotFoundError, PermissionError) as exc:
        if isinstance(exc, FileExistsError):
            send(error="同名输出已经存在，未覆盖。请重新预览。")
        elif isinstance(exc, PermissionError):
            send(error="没有读写权限或文件被占用。")
        elif isinstance(exc, ModuleNotFoundError):
            send(error="找不到 ArcPy。请检查 Pro 默认环境。")
        else:
            send(error=str(exc)[:200])
        sys.exit(1)
    except Exception:
        # Never relay raw geoprocessing messages or tracebacks to a model.
        errors = ""
        try:
            import arcpy
            errors = " ".join(arcpy.GetMessages(2).split())[:300]
        except Exception:
            pass
        send(error="ArcPy 未完成。请检查许可、输入锁、空间参考及磁盘空间。" + errors)
        sys.exit(1)
