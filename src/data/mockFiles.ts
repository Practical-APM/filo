export interface MockFileEntry {
  id: string
  filename: string
  extension: 'pdf' | 'xlsx' | 'docx' | 'md'
  path: string
  matchType: 'filename' | 'cell' | 'semantic'
  snippet: string
  cellPill?: {
    sheet: string
    row: number
    col: string
    value: string
  }
  keywords: string[]
  latencyMs: string
}

export const MOCK_FILES: MockFileEntry[] = [
  {
    id: 'f-ledger',
    filename: 'Q4_Vendor_Ledger.xlsx',
    extension: 'xlsx',
    path: '~/Documents/Finance/Q4_Vendor_Ledger.xlsx',
    matchType: 'cell',
    snippet: '1,000 rows × 20 cols · Exact cell index',
    cellPill: {
      sheet: 'Sheet1',
      row: 412,
      col: 'Invoice_ID',
      value: '8849',
    },
    keywords: [
      '8849',
      'invoice',
      'invoice_id',
      'ledger',
      'vendor',
      'q4',
      'sheet1',
      'excel',
      'xlsx',
    ],
    latencyMs: '1.2ms',
  },
  {
    id: 'f-contract',
    filename: 'Signed_Vendor_Agreement_Northwind.pdf',
    extension: 'pdf',
    path: '~/Documents/Legal/Signed_Vendor_Agreement_Northwind.pdf',
    matchType: 'semantic',
    snippet: 'Page 2 · Executed master services & payment schedule',
    keywords: [
      'signed',
      'vendor',
      'agreement',
      'contract',
      'last month',
      'northwind',
      'legal',
      'pdf',
    ],
    latencyMs: '18.4ms',
  },
  {
    id: 'f-payroll',
    filename: '2026_Contractor_Payouts.xlsx',
    extension: 'xlsx',
    path: '~/Downloads/2026_Contractor_Payouts.xlsx',
    matchType: 'cell',
    snippet: '420 rows × 14 cols · Exact cell index',
    cellPill: {
      sheet: 'Payouts',
      row: 89,
      col: 'Tax_Ref',
      value: 'TX-4092',
    },
    keywords: [
      'tx-4092',
      '4092',
      'contractor',
      'payouts',
      'tax',
      '2026',
      'excel',
      'xlsx',
    ],
    latencyMs: '1.4ms',
  },
  {
    id: 'f-brief',
    filename: 'Series_A_Data_Room_Checklist.docx',
    extension: 'docx',
    path: '~/Desktop/Series_A_Data_Room_Checklist.docx',
    matchType: 'filename',
    snippet: 'Cap table, IP assignments & incorporation filings',
    keywords: [
      'series',
      'data room',
      'checklist',
      'cap table',
      'docx',
      'desktop',
    ],
    latencyMs: '1.1ms',
  },
  {
    id: 'f-arch',
    filename: 'Local_Privacy_Guarantee.md',
    extension: 'md',
    path: '~/Documents/Specs/Local_Privacy_Guarantee.md',
    matchType: 'filename',
    snippet: 'Zero cloud calls · Read-only File::open contract',
    keywords: [
      'local',
      'privacy',
      'offline',
      'guarantee',
      'markdown',
      'md',
    ],
    latencyMs: '0.9ms',
  },
]

export const VOICE_PRESETS = [
  'invoice 8849',
  'signed vendor contract from last month',
  'contractor tax ref TX-4092',
]
