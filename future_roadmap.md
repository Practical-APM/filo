Here is the revised roadmap we put together for **FILO** (`FILO_Revised_Product_Roadmap.md`):

---

# FILO — Revised Product Roadmap

## Vision

Transform **FILO** from a voice/type-to-find file utility into an indispensable, local-first operating system intelligence layer. By starting with **Foundational OCR & Text Extraction**, FILO unlocks the underlying content layer of every local file—powering sub-second semantic search, frictionless OS handoff, in-place file triage, and on-device LLM parsing without ever compromising user privacy.

---

## Architecture & Product Flow

```mermaid
flowchart TD
 A[Local File System<br/>PDFs, Scans, Images, Docs] --> B[Phase 1: Foundational OCR & Text Extraction<br/>Background Ingestion & Content Layer]
 B --> C[(Local Semantic & Metadata Index)]
 C --> D[Phase 2: Sub-Second Semantic Search<br/>Voice & Text Overlay]
 D --> E{User Intent}
 E -->|Upload / Attach| F[Phase 3: Frictionless OS Handoff<br/>Clipboard Path & Dialog Injection]
 E -->|Organize / Transform| G[Phase 4: In-Place Triage & Manipulation<br/>Convert, Compress, Split, Rename, Bundle]
 E -->|Analyze / Summarize| H[Phase 5: On-Device Semantic Parsing<br/>Local LLM Q&A, Summaries & Action Items]
 F --> I[Target Browser / App Input]
 G --> J[Updated Local Asset]
 H --> K[Instant Clipboard / Overlay Output]

```

### ASCII Pipeline Overview

```text
[Local Files: PDFs / Images / Docs]
 │
 ▼
┌─────────────────────────────────────────┐
│ 1. FOUNDATIONAL OCR & TEXT EXTRACTION │ ◄── Unlocks raw text & visual data layer
└─────────────────────────────────────────┘
 │
 ▼
┌─────────────────────────────────────────┐
│ 2. SUB-SECOND SEMANTIC SEARCH │ ◄── Instant voice/text retrieval by content & metadata
└─────────────────────────────────────────┘
 │
 ┌───────┴───────┬─────────────────┐
 ▼ ▼ ▼
┌─────────────┐ ┌─────────────┐ ┌──────────────────┐
│ 3. HANDOFF │ │ 4. TRIAGE │ │ 5. ON-DEVICE │
│ Clipboard & │ │ Convert, │ │ PARSING │
│ Dialog Hook │ │ Zip, Split │ │ Local LLM Insights│
└─────────────┘ └─────────────┘ └──────────────────┘

```

---

## Phased Execution Plan

### Phase 1: Foundational OCR & Text Extraction (The Data Layer)

* **Objective:** Turn FILO from a filename pointer into a true document reader from day one.
* **Key Capabilities:**
* Lightweight background daemon performing local Optical Character Recognition (OCR) on screenshots, scanned PDFs, receipts, and images, alongside native text extraction for standard documents (DOCX, TXT, MD, PDF).
* Incremental, low-CPU indexing pipeline triggered on file creation/modification so new downloads and scans become readable within seconds.
* Structured local storage of extracted text chunks mapped to file paths and metadata.


* **Outcome:** Establishes the foundational content layer required for every downstream search, triage, and AI capability.



### Phase 2: Sub-Second Semantic & Hybrid Search

* **Objective:** Deliver instant, intent-driven file retrieval that outperforms native OS search (Spotlight / Windows Search).
* **Key Capabilities:**
* Unified local index combining filename/extension metadata with Phase 1 OCR & extracted text embeddings.
* Voice-to-query and rapid type-to-find overlay that matches concepts, spoken descriptions, and text inside images/documents (e.g., *"Find that invoice from last Tuesday"*).
* Instant inline document previews highlighting matched text snippets.


* **Outcome:** Users locate exact files in milliseconds even when they cannot remember filenames or folder locations.



### Phase 3: Frictionless OS & Browser Handoff

* **Objective:** Eliminate the drag-and-drop and native file-picker bottleneck across web forms and desktop apps.
* **Key Capabilities:**
* **Clipboard Path Leveraging:** Confirming a search result automatically copies the exact system path to the clipboard for instant `Cmd+V` / `Ctrl+V` pasting inside any file upload dialog.
* **Contextual Modal Awareness & Accessibility Hooking:** Optional OS Accessibility integration (`AXUIElement` on macOS, UI Automation on Windows) that detects active upload dialogs from browsers or messaging apps and injects the selected file path directly without replacing system dialogs or causing false-positive popups.


* **Outcome:** Bridges local file discovery directly into browser and application workflows with zero manual folder navigation.



### Phase 4: In-Place Triage, Safe Buffer & Context Intelligence (Complete)

* **Objective:** Let users verify, convert, resize, slice, and protect files directly inside the FILO overlay without opening external applications or modifying originals.
* **Key Capabilities:**
* **One-Keystroke Confirm & Insert (`Enter` / `Cmd+Enter`):** Clean Human-Buffer Preview Card showing filename, human file size, modified date, matching snippet, and target app before copying/pasting.
* **100% Local Action Pipelines (`Transform -> Stage` to `/tmp/filo-cache/`):**
  - PDF → Word (`.docx`), PDF → Page PNG, Compact PDF compression
  - Image resize (`1280px`), Compact JPEG / WebP conversion with automatic EXIF metadata strip
  - CSV/Excel Slice (extracting header + only rows matching the active search filter)
* **Personal File Dictionary, Voice Aliases & Frecency Auto-Ranking:** Pin voice/text nicknames (`"my PAN card"`, `"Q4 deck"`) directly to files and automatically boost recently/frequently selected files.
* **Foreground Context-Aware Ranking:** Automatically prioritize code/configs/docs in IDEs (`Cursor`, `VS Code`, `Terminal`) and PDFs, spreadsheets & decks in `Gmail`, `Slack`, and browsers.
* **Sensitive-File Guardrail Toggle (Enabled by Default):** Exclude `.ssh`, `Keychain`, `Passwords`, `*credentials*`, `*secret*`, `*seed*`, `*.pem`, `*.kdbx`, and custom blocked terms from both overlay search and MCP tools.

* **Outcome:** Bridges instant local lookup and safe last-mile preparation into one sub-3-second, strictly read-only reflex.



### Phase 5: On-Device Semantic Parsing & Intelligence

* **Objective:** Provide private, zero-cloud document synthesis and structured data extraction.
* **Key Capabilities:**
* Integration of a compact, quantized on-device LLM operating directly over the Phase 1 OCR/text layer.
* Voice and text prompts for instant summaries, key takeaways, translation, and action-item extraction (e.g., *"Summarize this contract and copy the renewal terms"*).
* Structured output delivery straight to the system clipboard or a lightweight scratchpad without launching source applications.


* **Outcome:** Completes FILO's evolution into an end-to-end local information engine—reading, finding, delivering, transforming, and synthesizing user data entirely on-device.