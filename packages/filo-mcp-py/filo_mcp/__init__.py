"""Zero-dependency local MCP client for Fi/o (stdio + 127.0.0.1 HTTP)."""

from __future__ import annotations

import json
import os
import platform
import shutil
import subprocess
import urllib.request
from pathlib import Path
from typing import Any, Dict, List, Optional


def resolve_filo_binary(explicit_path: Optional[str] = None) -> str:
    if explicit_path and Path(explicit_path).exists():
        return explicit_path
    env_bin = os.environ.get("FILO_BIN")
    if env_bin and Path(env_bin).exists():
        return env_bin

    system = platform.system()
    home = Path.home()
    candidates: List[Path] = []
    if system == "Darwin":
        candidates = [
            Path("/Applications/Filo.app/Contents/MacOS/filo"),
            home / "Applications/Filo.app/Contents/MacOS/filo",
        ]
    elif system == "Windows":
        local_app = Path(os.environ.get("LOCALAPPDATA", home / "AppData/Local"))
        candidates = [
            local_app / "Filo/filo.exe",
            Path(r"C:\Program Files\Filo\filo.exe"),
        ]
    else:
        candidates = [
            Path("/usr/bin/filo"),
            Path("/usr/local/bin/filo"),
            home / ".local/bin/filo",
            home / ".local/bin/Filo.AppImage",
            home / "Applications/Filo.AppImage",
            Path("/opt/filo/filo"),
        ]

    for c in candidates:
        if c.exists():
            return str(c)
    return shutil.which("filo") or "filo"


class FiloMcpClient:
    """Connect any Python agent workflow (LangGraph, CrewAI, OpenAI, Anthropic) to Fi/o locally."""

    def __init__(
        self,
        transport: str = "stdio",
        binary_path: Optional[str] = None,
        http_url: str = "http://127.0.0.1:3791",
        allowed_folders: Optional[List[str]] = None,
        token: Optional[str] = None,
    ) -> None:
        self.transport = transport
        self.binary_path = resolve_filo_binary(binary_path)
        self.http_url = http_url.rstrip("/")
        self.allowed_folders = allowed_folders or []
        self.token = token if token is not None else os.environ.get("FILO_MCP_TOKEN", "")
        self._proc: Optional[subprocess.Popen[str]] = None
        self._req_id = 1

    def _http_headers(self) -> Dict[str, str]:
        headers = {"Content-Type": "application/json"}
        if self.token:
            headers["X-Filo-Token"] = self.token
        return headers

    def __enter__(self) -> "FiloMcpClient":
        self.connect()
        return self

    def __exit__(self, *_exc: object) -> None:
        self.close()

    def connect(self) -> Dict[str, Any]:
        if self.transport == "http":
            with urllib.request.urlopen(f"{self.http_url}/health", timeout=3) as resp:
                return json.loads(resp.read().decode("utf-8"))
        cmd = [self.binary_path, "--mcp"]
        for folder in self.allowed_folders:
            cmd.extend(["--scope", folder])
        self._proc = subprocess.Popen(
            cmd,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            encoding="utf-8",
        )
        return self.request("initialize", {})

    def request(self, method: str, params: Optional[Dict[str, Any]] = None) -> Dict[str, Any]:
        req_id = self._req_id
        self._req_id += 1
        payload = {"jsonrpc": "2.0", "id": req_id, "method": method, "params": params or {}}
        if self.transport == "http":
            req = urllib.request.Request(
                f"{self.http_url}/mcp",
                data=json.dumps(payload).encode("utf-8"),
                headers=self._http_headers(),
                method="POST",
            )
            with urllib.request.urlopen(req, timeout=10) as resp:
                data = json.loads(resp.read().decode("utf-8"))
        else:
            if not self._proc or not self._proc.stdin or not self._proc.stdout:
                self.connect()
            assert self._proc and self._proc.stdin and self._proc.stdout
            self._proc.stdin.write(json.dumps(payload) + "\n")
            self._proc.stdin.flush()
            line = self._proc.stdout.readline()
            if not line:
                err_tail = ""
                if self._proc.stderr:
                    try:
                        err_tail = self._proc.stderr.read().strip()
                    except Exception:
                        err_tail = ""
                rc = self._proc.poll()
                raise RuntimeError(f"Filo MCP closed stdout unexpectedly (code={rc}): {err_tail}".strip())
            data = json.loads(line)
        if "error" in data and data["error"]:
            raise RuntimeError(data["error"].get("message", "Filo MCP error"))
        return data.get("result", {})

    def call_tool(self, name: str, arguments: Optional[Dict[str, Any]] = None) -> Dict[str, Any]:
        if self.transport == "http":
            req = urllib.request.Request(
                f"{self.http_url}/v1/call",
                data=json.dumps({"name": name, "arguments": arguments or {}}).encode("utf-8"),
                headers=self._http_headers(),
                method="POST",
            )
            with urllib.request.urlopen(req, timeout=10) as resp:
                data = json.loads(resp.read().decode("utf-8"))
            if "error" in data and data["error"]:
                raise RuntimeError(data["error"].get("message", "Filo MCP tool error"))
            res = data.get("result", {})
            return res.get("structuredContent", res)
        res = self.request("tools/call", {"name": name, "arguments": arguments or {}})
        return res.get("structuredContent", res)

    def search_local_files(self, query: str, mode: str = "hybrid", limit: int = 5) -> Dict[str, Any]:
        return self.call_tool("search_local_files", {"query": query, "mode": mode, "limit": limit})

    def get_file_handle(self, file_id: str) -> Dict[str, Any]:
        return self.call_tool("get_file_handle", {"file_id": file_id})

    def read_file_excerpt(self, file_id: str, chunk_offset: int = 0, max_chunks: int = 3) -> Dict[str, Any]:
        return self.call_tool(
            "read_file_excerpt",
            {"file_id": file_id, "chunk_offset": chunk_offset, "max_chunks": max_chunks},
        )

    def read_spreadsheet_rows(self, file_id: str, filter_text: Optional[str] = None, limit: int = 15) -> Dict[str, Any]:
        args: Dict[str, Any] = {"file_id": file_id, "limit": limit}
        if filter_text:
            args["filter"] = filter_text
        return self.call_tool("read_spreadsheet_rows", args)

    def get_document_outline(self, file_id: str) -> Dict[str, Any]:
        return self.call_tool("get_document_outline", {"file_id": file_id})

    def read_files_batch(self, file_ids: List[str], max_chunks_per_file: int = 2) -> Dict[str, Any]:
        return self.call_tool(
            "read_files_batch",
            {"file_ids": file_ids[:5], "max_chunks_per_file": max_chunks_per_file},
        )

    def list_recent_files(
        self, limit: int = 10, extension: Optional[str] = None, folder: Optional[str] = None
    ) -> Dict[str, Any]:
        args: Dict[str, Any] = {"limit": limit}
        if extension:
            args["extension"] = extension
        if folder:
            args["folder"] = folder
        return self.call_tool("list_recent_files", args)

    def as_openai_tools(self) -> List[Dict[str, Any]]:
        tools = self.request("tools/list").get("tools", [])
        return [
            {
                "type": "function",
                "function": {
                    "name": t["name"],
                    "description": t["description"],
                    "parameters": t["inputSchema"],
                },
            }
            for t in tools
        ]

    def as_anthropic_tools(self) -> List[Dict[str, Any]]:
        tools = self.request("tools/list").get("tools", [])
        return [
            {
                "name": t["name"],
                "description": t["description"],
                "input_schema": t["inputSchema"],
            }
            for t in tools
        ]

    def close(self) -> None:
        if self._proc:
            proc = self._proc
            self._proc = None
            try:
                if proc.stdin:
                    proc.stdin.close()
                proc.terminate()
                proc.wait(timeout=2)
            except Exception:
                try:
                    proc.kill()
                    proc.wait(timeout=1)
                except Exception:
                    pass
