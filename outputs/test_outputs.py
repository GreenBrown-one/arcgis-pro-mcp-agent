"""Synthetic contract checks. No GIS license or external service needed."""
import json
import io
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path
import tempfile
import threading
import unittest

import plans
import engine
import session
import worker
import cli
from contextlib import redirect_stdout
from unittest.mock import patch


def sample(kind="demo", **fields):
    return json.dumps(dict(plans.example(kind), **fields), ensure_ascii=False)


class PlanTests(unittest.TestCase):
    def test_all_supported_inputs(self):
        for kind in plans.KINDS:
            plan = plans.parse_plan(kind, sample(kind))
            self.assertEqual(plans.parse_plan(kind, plan.wire()), plan)

    def test_fenced_json(self):
        self.assertEqual(plans.parse_plan("demo", "```json\n" + sample() + "\n```").theme, "jade")

    def test_injection_and_invalid_json(self):
        for request in [sample(path="sample.tif"), sample(sql="select"), sample(script="run"),
                        sample(title="<BOL>"), sample(title="A\nB"), sample(title=".."),
                        sample(outputs=["pdf", "pdf"]), sample(outputs=[{}]), sample(theme=[]),
                        sample(action="exec"), sample(dpi=True), sample(dpi=150.0), sample(outputs=[]),
                        '{"error":"text"}', sample()[:-1] + ', "theme":"blue"}', "not JSON", "x"*4100]:
            with self.assertRaises(ValueError):
                plans.parse_plan("demo", request)

    def test_match_task_to_type(self):
        for kind in ("layout", "raster"):
            with self.assertRaises(ValueError):
                plans.parse_plan(kind, sample(kind, action="buffer", meters=12))
        with self.assertRaises(ValueError):
            plans.parse_plan("layout", sample("layout", outputs=["aprx"]))

    def test_buffer_range_and_units(self):
        for m in (True, 0, -1, 100001, "1", 1.5):
            with self.assertRaises(ValueError):
                plans.parse_plan("vector", sample("vector", action="buffer", meters=m))
        self.assertEqual(plans.parse_plan("vector", sample("vector", action="buffer", meters=50)).meters, 50)

    def test_required_outputs_visible_in_preview(self):
        plan = plans.parse_plan("raster", sample("raster", outputs=["png"]))
        self.assertEqual(plan.outputs, ("aprx", "tif", "png"))
        self.assertIn("APRX", plan.describe())

    def test_reject_insecure_or_embedded_secrets(self):
        for uri in ("http://example.org", "file:///input", "https://user:pwd@example.org",
                    "https://example.org/?key=pass", "https://example.org/#fragment",
                    "http://127.0.0.1.example.org/", "https://host:0", "https://host\\path"):
            with self.assertRaises(ValueError):
                plans.endpoint(uri)

    def test_corresponding_prompt(self):
        self.assertIn("APRX", plans.prompt("layout", "导出 PDF"))
        for value in ("  ", "字"*1201):
            with self.assertRaises(ValueError):
                plans.prompt("layout", value)


class FileTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.h = Path(temp.name)
        self.file = self.h / "fixture.tif"
        self.file.write_bytes(b"synthetic")

    def test_confirmation(self):
        ticket = engine.preview("demo", sample(), "", "", self.h)
        with self.assertRaises(ValueError):
            engine.execute(ticket, False)
        with self.assertRaises(ValueError):
            session.run_job(ticket, 1, print)
        with self.assertRaises(ValueError):
            worker.main(io.BytesIO(b'{"confirmed":false}'))
        self.assertFalse(ticket.output.exists())

    def test_cli_preview_no_files_or_paths(self):
        source = self.h/"test.json"
        source.write_text(sample(), encoding="utf8")
        args = ["--plan", str(source), "--kind", "demo", "--output", str(self.h)]
        stream = io.StringIO()
        with redirect_stdout(stream):
            self.assertEqual(cli.main(args), 0)
        self.assertNotIn(self.h.name, stream.getvalue())
        self.assertTrue(json.loads(stream.getvalue())["requiresLocalConfirmation"])
        with redirect_stdout(io.StringIO()), patch("sys.stdin.isatty",return_value=False):
            self.assertEqual(cli.main(args + ["--run"]), 2)
        self.assertFalse(list(self.h.glob("GIS_*")))

    def test_existing_destination(self):
        ticket = engine.preview("demo", sample(), "", "", self.h)
        ticket.output.mkdir()
        with self.assertRaises(FileExistsError):
            engine.execute(ticket, True)

    def test_data_change_before_execute(self):
        ticket = engine.preview("raster", sample("raster"), self.file, "", self.h)
        self.file.write_bytes(b"changed")
        with self.assertRaisesRegex(ValueError, "输入已变化"):
            engine.execute(ticket, True)
        self.assertFalse(ticket.output.exists())

    def test_sidecar_change(self):
        old = engine.fingerprint(self.file)
        self.file.with_suffix(".tfw").write_text("test")
        self.assertNotEqual(engine.fingerprint(self.file), old)

    def test_gdb_member(self):
        gdb = self.h/"test.gdb"
        gdb.mkdir()
        (gdb/"record").write_bytes(b"demo")
        for name in ("../data", "x\\y", "a*","a/b/c","","x:stream"):
            with self.assertRaises(ValueError):
                engine.preview("vector", sample("vector"), gdb, name, self.h)
        self.assertEqual(engine.preview("vector", sample("vector"), gdb, "测试/图层", self.h).member,"测试/图层")
        with self.assertRaises(ValueError):
            engine.preview("vector", sample("vector"), gdb, "abc", gdb)

    def test_worker_binding(self):
        ticket = engine.preview("demo", sample(), "", "", self.h)
        request = session.payload(ticket)
        request["job"] = "../a"
        with self.assertRaises(ValueError):
            worker.main(io.BytesIO(json.dumps(request).encode()))
        self.assertFalse(ticket.output.exists())

    def test_no_request_or_credentials_passed_to_worker(self):
        ticket = engine.preview("demo", sample(), "", "", self.h)
        self.assertFalse({"key", "apiKey", "prompt", "address", "model"} & session.payload(ticket).keys())


class ServiceTests(unittest.TestCase):
    def request(self, code, reply):
        self.received = []
        records = self.received
        class Handler(BaseHTTPRequestHandler):
            def do_POST(self):
                content = self.rfile.read(int(self.headers["Content-Length"]))
                records.append((self.path, json.loads(content), self.headers.get("Authorization")))
                self.send_response(code)
                self.send_header("Location", "/ignored")
                self.end_headers()
                self.wfile.write(reply)

            def log_message(self, *args):
                pass

        with HTTPServer(("127.0.0.1", 0), Handler) as server:
            thread = threading.Thread(target=server.serve_forever, daemon=True)
            thread.start()
            try:
                url = "http://127.0.0.1:%s/v1/chat/completions" % server.server_port
                return plans.ask(url, "demo-model", "example", plans.prompt("demo", "生成分布图"))
            finally:
                server.shutdown()
                thread.join()

    def test_compatible_interface(self):
        content = json.dumps({"choices": [{"message": {"content": sample()}}]}).encode()
        raw = self.request(200, content)
        self.assertEqual(plans.parse_plan("demo", raw).action, "map")
        self.assertEqual(len(self.received), 1)
        path, body, authorization = self.received[0]
        self.assertEqual(authorization, "Bearer example")
        self.assertEqual(path,"/v1/chat/completions")
        self.assertEqual(set(body), {"messages", "model", "stream", "max_tokens"})
        self.assertEqual(body["messages"], [{"role":"user","content":plans.prompt("demo", "生成分布图")}])

    def test_no_redirect_or_retry(self):
        for code in (302, 401, 429, 500):
            with self.assertRaisesRegex(ValueError, str(code)):
                self.request(code, b"")
            self.assertEqual(len(self.received), 1)

    def test_refuses_invalid_response(self):
        for reply in (b"not JSON", b"{}", b"x"*65537):
            with self.assertRaises(ValueError):
                self.request(200, reply)


if __name__ == "__main__":
    unittest.main()
