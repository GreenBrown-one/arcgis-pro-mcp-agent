"""Windows UI. No automatic model calls and no free-form execution."""
import sys
from pathlib import Path

APP = Path(__file__).resolve().parent
sys.path.insert(0, str(APP))
import json
import os
import queue
import threading
import tkinter as tk
from tkinter import filedialog, messagebox, ttk

from plans import KINDS, ask, endpoint, example, parse_plan, prompt
from engine import preview
from session import run_job

BG = "#eef3f4"
NAVY = "#163443"
TEAL = "#007769"
GRAY = "#516875"
PAPER = "#ffffff"
FONT = "Microsoft YaHei UI"
SOURCES = ("合成示例 · 无需准备数据", "SHP 矢量文件", "GDB 要素类", "TIFF / GeoTIFF", "APRX 已有布局")
TYPES = ("demo", "vector", "vector", "raster", "layout")
SAMPLE = "给我做一张示例街区 120 米缓冲区图，标题用示例街区缓冲带分布图，青绿色，150 dpi，保留工程、数据库、PDF、PNG 和统计表。"


def label(parent, text, size=10, color=NAVY, bold=False, **kwargs):
    return tk.Label(parent, text=text, fg=color, bg=parent.cget("bg"), anchor="w", justify="left",
                    font=(FONT, size, "bold" if bold else "normal"), **kwargs)


def button(parent, text, action, primary=False):
    return tk.Button(parent, text=text, command=action, relief="flat", bd=0, cursor="hand2",
                     padx=12, pady=7, font=(FONT, 10, "bold" if primary else "normal"),
                     bg=TEAL if primary else "#e7efef", fg=PAPER if primary else NAVY,
                     activebackground="#d0e6e2", activeforeground=NAVY)


def textbox(parent, height, mono=False):
    return tk.Text(parent, height=height, wrap="word", bg="#f7f9fa", fg=NAVY, insertbackground=NAVY,
                   relief="flat", highlightthickness=1, highlightbackground="#cedcde", highlightcolor=TEAL,
                   font=("Consolas" if mono else FONT, 11), padx=10, pady=9, width=30, undo=True)


def settext(box, value):
    box.delete("1.0", "end")
    box.insert("1.0", value)


class Window:
    def __init__(self, root):
        self.root = root
        root.title("ArcGIS 成果工作台   ·   0.3.0")
        root.configure(bg=BG)
        root.geometry("1090x730")
        root.minsize(940, 660)
        root.option_add("*Font", (FONT, 10))
        root.protocol("WM_DELETE_WINDOW", self.close)
        self.busy = False
        self.completed = None
        self.events = queue.Queue()
        self.source = tk.StringVar()
        self.member = tk.StringVar()
        self.output = tk.StringVar()
        self.address = tk.StringVar(value="http://127.0.0.1:11434/v1/chat/completions")
        self.model = tk.StringVar()
        top = tk.Frame(root, bg=NAVY, padx=24, pady=15)
        top.pack(fill="x")
        label(top, "ArcGIS  成果工作台", 18, PAPER, True).pack(side="left")
        label(top, "LLM 方案   /   本机 ArcPy 制图   /   成果核验", 10, "#b8dcd5").pack(side="right")
        bottom = tk.Frame(root, bg=BG, padx=25, pady=12)
        bottom.pack(side="bottom", fill="x")
        self.open_button = button(bottom, "打开成果目录", self.open_output)
        self.open_button.pack(side="right")
        self.open_button.configure(state="disabled")
        self.status = label(bottom, "首次体验可直接选择输出目录，使用右侧示例方案。", color=GRAY, wraplength=690)
        self.status.pack(side="left", fill="x", expand=True)
        body = tk.Frame(root, bg=BG)
        body.pack(fill="both", expand=True, padx=18, pady=(18, 0))
        body.columnconfigure((0, 1), weight=1, uniform="col")
        body.rowconfigure(0, weight=1)
        left, right = [tk.Frame(body, bg=PAPER, padx=20, pady=15) for _ in range(2)]
        left.grid(row=0, column=0, sticky="nsew", padx=(0, 8))
        right.grid(row=0, column=1, sticky="nsew", padx=(8, 0))
        label(left, "01    选择本机数据", 13, TEAL, True).pack(fill="x", pady=(0, 9))
        self.selector = ttk.Combobox(left, values=SOURCES, state="readonly", font=(FONT, 10))
        self.selector.pack(fill="x", ipady=4)
        self.selector.bind("<<ComboboxSelected>>", self.change_source)
        self.src_line = label(left, "", color=GRAY, wraplength=390)
        self.src_line.pack(fill="x", pady=(8, 3))
        self.picker = button(left, "选择输入", self.pick_source)
        self.picker.pack(fill="x")
        self.member_label = label(left, "", color=GRAY)
        self.member_label.pack(fill="x", pady=(7, 3))
        self.member_box = ttk.Entry(left, textvariable=self.member, font=(FONT, 10))
        self.member_box.pack(fill="x", ipady=3)
        label(left, "02    描述想要的成果", 13, TEAL, True).pack(fill="x", pady=(16, 7))
        self.need = textbox(left, 4)
        self.need.pack(fill="both", expand=True)
        self.need.bind("<<Modified>>", self.need_changed)
        actions = tk.Frame(left, bg=PAPER)
        actions.pack(fill="x", pady=(10, 7))
        button(actions, "复制给任意 LLM", self.copy_request).pack(side="left")
        button(actions, "连接模型生成方案", self.connect, True).pack(side="right")
        label(left, "可将提示词发给已有对话助手，再粘贴返回的 JSON。直接连接只发送提示词和需求，可能产生费用。", 9, GRAY,
              wraplength=395).pack(fill="x")
        label(right, "03    核对模型方案", 13, TEAL, True).pack(fill="x")
        row = tk.Frame(right, bg=PAPER)
        row.pack(fill="x", pady=(9, 7))
        button(row, "粘贴方案", self.paste).pack(side="left")
        button(row, "载入本地示例", self.load_example).pack(side="left", padx=7)
        button(row, "检查方案", self.check).pack(side="right")
        self.raw = textbox(right, 8, True)
        self.raw.pack(fill="both", expand=True)
        self.hint = label(right, "", 9, GRAY, wraplength=398)
        self.hint.pack(fill="x", pady=(8, 6))
        label(right, "04    生成到新目录", 13, TEAL, True).pack(fill="x", pady=(8, 8))
        button(right, "选择输出位置", self.pick_output).pack(fill="x")
        self.location = label(right, "将在所选位置新建独立子目录。", 9, GRAY, wraplength=398)
        self.location.pack(fill="x", pady=(8, 10))
        button(right, "预览范围并确认生成", self.generate, True).pack(fill="x", side="bottom")
        self.selector.current(0)
        self.change_source()
        self.root.after(120, self.poll)

    def close(self):
        if self.busy:
            self.say("任务进行中，请等本次操作结束后再关闭。")
            return
        self.root.destroy()

    def say(self, message):
        self.status.configure(text=message)

    def kind(self):
        return TYPES[self.selector.current()]

    def change_source(self, _event=None):
        i = self.selector.current()
        self.source.set("")
        self.member.set("")
        self.src_line.configure(text="用 9 个合成面演示，无需外部文件。" if not i else "只打开可信资料。工程可能引用外部数据。")
        self.picker.configure(state="normal" if i else "disabled", text="选择 .gdb 文件夹" if i == 2 else "选择本机文件")
        self.member_label.configure(text={2: "要素类名，可填 数据集/要素类", 4: "布局名（精确匹配）"}.get(i, "无需填写子项"))
        self.member_box.configure(state="normal" if i in (2, 4) else "disabled")
        settext(self.need, [SAMPLE, "用青绿色绘制要素分布图，导出全部格式。", "对每个要素做 100 米缓冲，导出全部格式。",
                            "制作栅格分布图，保留数据副本并导出 PDF 和 PNG。", "按原布局导出 300 dpi 的 PDF 和 PNG。"][i])
        self.load_example()

    def load_example(self):
        sample = example(self.kind())
        if self.kind() == "demo":
            sample = json.loads((APP / "example.json").read_text(encoding="utf8"))
        elif self.selector.current() == 2:
            sample.update(action="buffer", meters=100, title="要素缓冲区")
        elif self.kind() == "layout":
            sample.update(dpi=300)
        self.set_plan(sample)
        self.say("当前为本地示例。执行以右侧方案为准，编辑需求后请重新生成方案。")

    def need_changed(self, _event=None):
        if self.need.edit_modified():
            self.need.edit_modified(False)
            settext(self.raw, "")
            self.hint.configure(text="需求已改动，请重新生成、粘贴方案或载入本地示例。")
            self.say("已清空旧方案，避免按上一条需求生成成果。")

    def set_plan(self, data):
        self.need.edit_modified(False)
        lines = [json.dumps(k) + ": " + json.dumps(v, ensure_ascii=False) for k, v in data.items()]
        settext(self.raw, "{\n  " + ",\n  ".join(lines) + "\n}")
        self.hint.configure(text="执行前请核对操作、距离和格式。可在上方直接修改 JSON。")

    def pick_source(self):
        i = self.selector.current()
        if i == 2:
            value = filedialog.askdirectory(title="选择整个 .gdb 文件夹", mustexist=True)
        elif i:
            value = filedialog.askopenfilename(filetypes=[(SOURCES[i], {1:"*.shp",3:"*.tif *.tiff",4:"*.aprx"}[i])])
        else:
            return
        if value:
            self.source.set(value)
            self.src_line.configure(text=Path(value).name)
            self.member.set("")

    def pick_output(self):
        value = filedialog.askdirectory(mustexist=True)
        if value:
            self.output.set(value)
            self.location.configure(text=value)

    def get_prompt(self):
        return prompt(self.kind(), self.need.get("1.0", "end-1c"))

    def copy_request(self):
        try:
            text = self.get_prompt()
            self.root.clipboard_clear()
            self.root.clipboard_append(text)
            self.say("已复制需求与方案规范。请核对内容后发送给模型，返回后点“粘贴方案”。")
        except (ValueError, tk.TclError):
            self.say("复制失败。请填写 1 至 1200 字的需求，检查剪贴板。")

    def paste(self):
        try:
            self.need.edit_modified(False)
            settext(self.raw, self.root.clipboard_get()[:4097])
            self.check()
        except tk.TclError:
            self.say("剪贴板里没有文本。")

    def check(self):
        try:
            value = self.raw.get("1.0", "end-1c")
            plan = parse_plan(self.kind(), value)
            self.need.edit_modified(False)
            self.hint.configure(text=plan.describe())
            self.say("已通过格式检查。核对最终预览后才会生成文件。")
            return plan
        except ValueError as exc:
            self.hint.configure(text=str(exc))
            self.say("未通过检查，请修改右侧方案。")

    def background(self, func, success):
        if self.busy:
            return
        self.busy = True
        self.root.attributes("-disabled", True)
        def work():
            try:
                result = func()
                self.events.put(("success", success, result))
            except (ValueError, OSError) as exc:
                self.events.put(("error", None, str(exc)[:340]))
            except Exception:
                self.events.put(("error", None, "任务未完成，请检查接口、文件与本机环境。"))
        threading.Thread(target=work, daemon=True).start()

    def poll(self):
        try:
            while True:
                event, callback, result = self.events.get_nowait()
                if event == "progress":
                    self.say(result)
                    continue
                self.root.attributes("-disabled", False)
                self.busy = False
                if event == "success":
                    callback(result)
                else:
                    self.say("本次操作未完成，未自动重试。")
                    messagebox.showerror("未完成", result, parent=self.root)
        except queue.Empty:
            pass
        finally:
            self.root.after(120, self.poll)

    def connect(self):
        try:
            text = self.get_prompt()
        except ValueError as exc:
            self.say(str(exc))
            return
        box = tk.Toplevel(self.root)
        box.title("一次模型请求")
        box.configure(bg=PAPER, padx=20, pady=18)
        box.transient(self.root)
        box.grab_set()
        key = tk.StringVar()
        for name, var in (("兼容 Chat Completions 的完整 URL", self.address),
                          ("模型名称", self.model), ("API 密钥（本地服务可留空，本次使用）", key)):
            label(box, name).pack(fill="x", pady=4)
            ttk.Entry(box, textvariable=var, show="*" if var is key else "", width=65).pack(fill="x", ipady=4)
        label(box, "以下为实际发送的提示词。另含模型名及请求参数，密钥仅发往所填接口。", 9, GRAY).pack(fill="x", pady=8)
        content = textbox(box, 10)
        content.insert("1.0", text)
        content.configure(state="disabled")
        content.pack(fill="both", expand=True)
        def send():
            address, model = self.address.get().strip(), self.model.get().strip()
            try:
                endpoint(address)
            except ValueError:
                messagebox.showerror("接口无效", "请使用 HTTPS 或本机 HTTP 的完整服务地址。", parent=box)
                return
            secret = key.get()
            key.set("")
            box.destroy()
            self.say("正在向所选服务请求一次 JSON 方案…")
            settext(self.raw, "")
            def received(raw):
                settext(self.raw, raw)
                self.check()
            self.background(lambda: ask(address, model, secret, text), received)
        button(box, "确认发送一次", send, True).pack(fill="x", pady=(12, 0))

    def generate(self):
        plan = self.check()
        if not plan:
            return
        if self.kind() != "demo" and not self.source.get():
            self.say("请先选择输入文件或 GDB。")
            return
        if not self.output.get():
            self.pick_output()
        if not self.output.get():
            return
        args = (plan.kind, plan.wire(), self.source.get(), self.member.get().strip(), self.output.get())
        self.say("正在核验本机路径和文件指纹，大型数据可能需要较长时间…")
        self.background(lambda: preview(*args), self.confirm)

    def confirm(self, ticket):
        if not messagebox.askokcancel("一次性确认 · 新建成果", ticket.summary(), parent=self.root, default="cancel"):
            self.say("已取消。没有创建成果。")
            return
        self.completed = None
        self.open_button.configure(state="disabled")
        self.say("正在启动 ArcPy…")
        self.background(lambda: run_job(ticket, True, lambda s: self.events.put(("progress", None, s))), self.finished)

    def finished(self, path):
        self.completed = path
        self.open_button.configure(state="normal")
        self.say("已生成并核验  " + path.name + "。请打开成果目录检查图面和数据。")

    def open_output(self):
        if self.completed and self.completed.is_dir():
            os.startfile(self.completed)


def startup():
    root = tk.Tk()
    if sys.argv[1:] == ["--self-test"]:
        root.withdraw()
        window = Window(root)
        root.update()
        plan = window.check()
        root.destroy()
        import arcpy
        if not plan or plan.kind != "demo" or plan.meters != 120 or not hasattr(arcpy.mp, "CreateArcGISProject"):
            raise RuntimeError("缺少示例方案或所需 ArcPy 功能。")
        return
    Window(root)
    root.mainloop()


if __name__ == "__main__":
    startup()
