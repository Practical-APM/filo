# `filo-mcp`

Zero-dependency Python MCP & HTTP client for **Fi/o** (`stdio` and localhost `127.0.0.1:3791`).

```python
from filo_mcp import FiloMcpClient

with FiloMcpClient(allowed_folders=["~/Documents/Finance"]) as filo:
    # Or HTTP localhost bridge: FiloMcpClient(transport="http", token=os.environ.get("FILO_MCP_TOKEN"))
    hits = filo.search_local_files("8849")
    rows = filo.read_spreadsheet_rows(hits["results"][0]["fileId"], filter_text="8849")
    print(rows)
```

Requires Fi/o installed locally on macOS, Windows, or Linux (`filo --mcp`).
