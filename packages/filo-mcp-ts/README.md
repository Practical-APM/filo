# `@filo/mcp-client`

Zero-dependency TypeScript / Node client for **Fi/o** (`stdio` and localhost `127.0.0.1:3791`).

```ts
import { FiloMcpClient } from '@filo/mcp-client'

const filo = new FiloMcpClient({ allowedFolders: ['~/Documents/Finance'] })
// Or HTTP localhost bridge: new FiloMcpClient({ transport: 'http', token: process.env.FILO_MCP_TOKEN })
await filo.connect()
const hits = await filo.searchLocalFiles('8849')
console.log(hits)
filo.close()
```

Requires Fi/o installed locally on macOS, Windows, or Linux (`filo --mcp`).
