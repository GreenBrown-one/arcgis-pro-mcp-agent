"""Preview -> human approval -> run, for local clients without the desktop or MCP."""
from pathlib import Path
import argparse
import hashlib
import hmac
import json
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import engine
from session import run_job


def binding(ticket):
    fields = [ticket.plan.kind, ticket.plan.wire(), str(ticket.source), ticket.member,
              ticket.source_hash, ticket.parent_id]
    return hashlib.sha256(json.dumps(fields, ensure_ascii=False).encode()).hexdigest()


def main(argv=None):
    cli = argparse.ArgumentParser(description="在本机预览模型方案，人工确认后执行。请勿把本机路径或确认信息发送给模型。")
    cli.add_argument("--plan", type=Path, required=True, help="本地 JSON 方案")
    cli.add_argument("--kind", choices=("demo", "vector", "raster", "layout"), required=True)
    cli.add_argument("--input", default="", help="本地 SHP、GDB、TIFF 或 APRX 完整路径")
    cli.add_argument("--member", default="", help="GDB 要素类或 APRX 布局名")
    cli.add_argument("--output", required=True, help="已有本地输出根目录")
    cli.add_argument("--run", action="store_true", help="预览后在终端确认本次操作")
    opts = cli.parse_args(argv)
    path = engine.local(opts.plan.absolute(), False)
    if path.suffix.lower() != ".json" or path.stat().st_size > 16384:
        raise ValueError("请选择小于 16 KiB 的 JSON 方案文件。")
    ticket = engine.preview(opts.kind, path.read_text("utf-8-sig"), opts.input, opts.member, opts.output)
    if not opts.run:
        print(json.dumps({"state": "preview", "kind": ticket.plan.kind,
                          "plan": json.loads(ticket.plan.wire()), "fingerprint": binding(ticket),
                          "requiresLocalConfirmation": True}, ensure_ascii=False))
        return 0
    print(ticket.summary())
    code = ticket.job[-8:]
    if not sys.stdin.isatty() or not hmac.compare_digest(input(f"核对后输入 {code} 确认本次生成，其他输入取消  ").strip().encode(), code.encode()):
        print("已取消，未创建成果。")
        return 2
    print(run_job(ticket, True, print))
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (ValueError, OSError, EOFError) as error:
        print(str(error), file=sys.stderr)
        sys.exit(1)
