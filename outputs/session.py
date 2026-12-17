import json
import os
from pathlib import Path
import subprocess
import sys


def payload(ticket):
    return dict(kind=ticket.plan.kind, plan=ticket.plan.wire(),
                source=str(ticket.source) if ticket.source else "", member=ticket.member,
                parent=str(ticket.parent), parentId=ticket.parent_id,
                digest=ticket.source_hash, job=ticket.job, confirmed=True)


def run_job(ticket, confirmed, notify):
    if confirmed is not True:
        raise ValueError("请先确认执行范围。")
    data = json.dumps(payload(ticket), ensure_ascii=False).encode("utf8")
    if len(data) > 60000:
        raise ValueError("任务路径过长，请缩短路径。")
    script = Path(__file__).resolve().with_name("worker.py")
    env = {k: v for k, v in os.environ.items() if k.upper() in {
        "SYSTEMROOT", "WINDIR", "SYSTEMDRIVE", "PATH", "TMP", "TEMP", "USERPROFILE",
        "APPDATA", "LOCALAPPDATA", "PROGRAMDATA", "PROGRAMFILES", "PROGRAMFILES(X86)",
        "PROGRAMW6432", "HOMEDRIVE", "HOMEPATH", "COMPUTERNAME", "USERNAME", "COMSPEC",
        "COMMONPROGRAMFILES", "PUBLIC", "ESRI_SOFTWARE_CLASS", "ARCGIS_LICENSE_FILE"}}
    error = "运行中断，请核对 ArcPy 环境。"
    done = False
    with subprocess.Popen([sys.executable, "-I", "-B", "-X", "utf8", str(script)],
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                          env=env, creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0)) as child:
        try:
            child.stdin.write(data + b"\n")
        finally:
            child.stdin.close()
        for line in child.stdout:
            if not line.startswith(b"GIS_OUTPUT "):
                continue
            message = json.loads(line[11:])
            if "progress" in message:
                notify(message["progress"])
            if "error" in message:
                error = message["error"]
            if message.get("done") is True:
                done = True
        code = child.wait()
    if code or not done or not (ticket.output / "verified.json").is_file():
        raise ValueError(error)
    return ticket.output
