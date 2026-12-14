<p align="center"><a href="README.zh-CN.md">简体中文</a> · <strong>English</strong></p>

<div align="center">
  <img src="docs/mark.svg" alt="Agents_Workbench icon" width="56" height="56">
  <h1>Agents_Workbench</h1>
  <p>Pick up where you left off across AI agents.<br>Check recent work in one desktop window, preview results inline, and reopen supported conversations.</p>
  <p>v0.1.0 · Windows x64 · <a href="https://slyn1213.github.io/Agents_Workbench/?lang=en">Project page</a> · <a href="#getting-started">Getting started</a> · <a href="https://github.com/slyn1213/Agents_Workbench/releases/tag/v0.1.0">Release notes</a></p>
</div>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/workbench-agent-tiles-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="docs/images/workbench-agent-tiles-light.png">
  <img alt="Agents_Workbench desktop window in Agent thumbnail view showing grouped cards for Antigravity, Codex (Inspect workbench session preview), and WorkBuddy" src="docs/images/workbench-agent-tiles-light.png" width="100%">
</picture>

<p align="center"><em>Agent → Thumbnails (<code>缩略图</code>) view, adapting to GitHub light and dark themes. The desktop UI is currently in Simplified Chinese; captions below translate key on-screen controls. All timestamps, counts, and tasks shown come from isolated demo data.</em></p>

---

## Why Agents_Workbench

Running several AI assistants across a workday—asking one to investigate an issue in the morning and another to revise a layout in the afternoon—often ends with a vague sense that *one of them finished*. Opening each app one by one just to check progress breaks focus.

**Agents_Workbench** gathers readable local records from your connected desktop agents into one calm Windows window:

- **See what moved** — spot recent updates, live running tasks, and unread replies in one place.
- **Preview before switching** — expand summaries, UI samples, or linked source details inline.
- **Return when ready** — jump back into supported source apps to pick up the conversation.
- **Bring your own agents** — report custom workflows into the same board via the local Agent API.

## One minute with Agents_Workbench

Returning to your desk in the afternoon, several assistants have new activity. Follow one Codex item—**检查工作台的会话预览** (*Inspect workbench session preview*)—from first glance to follow-up:

### 1. Spot new activity in Recent Work

Open **Recent Work (`最近工作`)** in chronological **List (`列表`)** mode. Updates from every connected source appear newest first under date groups (`今天` / *Today*), with unread blue dots, read checkmarks, and green `运行中` (*Running*) indicators. At `15:36`, Codex has an unread update on **检查工作台的会话预览**.

<img alt="Agents_Workbench Recent Work list view in light mode showing chronological updates across Antigravity, Codex, WorkBuddy, ClawChat, and DeepSeek Harness, including the 15:36 Codex task" src="docs/images/workbench-recent-light.png" width="100%">

*Recent Work → List (`列表`) view in light mode. Press `Ctrl+K` to search titles, steps, or agents within the current view, or filter by source along the top bar.*

### 2. Switch cleanly across two view layers

Both **Recent Work (`最近工作`)** and **Workflow Index (`工作流索引`)** use a two-layer switcher:

1. **Top bar**: switch between chronological **List (`列表`)**, **Thumbnails (`缩略图`)**, or **Agent (`Agent`)** grouping.
2. **Inside Agent view**: toggle between high-density **Detail (`详情`)** rows and **Thumbnails (`缩略图`)** cards while keeping the same grouping and recency order.

Groups and items sort by most recent update (undated records appear last). When viewing multiple sources, each group defaults to its latest 3 items with expand toggles (`另 X 条` / `全部展开`); filtering a single source or searching displays all matching results. Switching inside Agent view preserves expanded previews, and view preferences are remembered locally.

<details>
<summary>Compare with Agent → Detail (<code>详情</code>) view (light &amp; dark)</summary>

<br>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/workbench-agent-detail-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="docs/images/workbench-agent-detail-light.png">
  <img alt="Agents_Workbench Agent detail view showing compact grouped rows for Antigravity, Codex, WorkBuddy, ClawChat, and DeepSeek Harness" src="docs/images/workbench-agent-detail-light.png" width="100%">
</picture>

*Agent → Detail (`详情`) view keeps all five groups compact while preserving identical group and recency ordering.*

</details>

### 3. Preview the result inline

On the Codex thumbnail card (shown in the hero image above), click **View result (`看结果`)** to inspect the summary and linked artifacts directly underneath without leaving the window:

<img alt="Close-up of the expanded Codex card in dark mode for Inspect workbench session preview, showing Collapse, Back to Codex, summary text, View UI sample, and Details & source links" src="docs/images/workbench-codex-preview-crop.png" width="100%">

*Close-up in dark mode after clicking View result (`看结果`). The toggle updates to Collapse (`收起`) and reveals the summary alongside **View UI sample (`查看界面样例`)** and **Details & source (`详情与原件`)**.*

### 4. Return to Codex to continue

Ready to continue the thread? Click **Back to Codex (`回到 Codex`)** beside `收起` / `看结果`. *(The close-up above shows the handoff entry before leaving the workbench; when a session ID is linked, Agents_Workbench asks Codex to reopen that conversation.)*

## Supported sources & handoff

Agents_Workbench connects five built-in local sources plus a local API for custom agents. What you can inspect and where each return button goes are separated below:

| Source | What you can see | Where the button returns |
| --- | --- | --- |
| **Codex** | Local sessions, readable progress, and workflow notes | Requests the Codex app to open the session when a session ID is linked; unlinked workflows open the app only |
| **Antigravity** | Local primary sessions, summaries, and child sub-sessions | On Windows, locates and verifies the primary session by ID (requires sign-in and recognizable window/UI controls); sub-sessions return to their parent primary conversation |
| **WorkBuddy** | Local work records, logged steps, and scheduled-task info | Passes valid session IDs to the WorkBuddy client to open; scheduled records are not always linked to a conversation |
| **ClawChat** | Local group logs from connected work groups (direct/private chats excluded) | Attempts to locate registered project groups; other groups usually open the app only. Does not split multiple topics in one group into separate tasks |
| **DeepSeek Harness** | Local sessions, turns, or summaries | Opens the app; jumping to a specific conversation is not guaranteed yet |
| **Custom agents (Local API)** | Workflows reported through the local Agent API | Inspect reported content inside the workbench; no remote task dispatch or generic app jump |

## Getting started

**Environment**: Windows x64 with Microsoft Edge WebView2. Built with Tauri, React, Rust, and a local SQLite index, with light and dark themes (Simplified Chinese UI).

1. [Download the Windows x64 installer from the v0.1.0 release](https://github.com/slyn1213/Agents_Workbench/releases/tag/v0.1.0). Check its SHA-256 against the release notes before running it. Microsoft Edge WebView2 is required.
2. **Launch and confirm sources**: Open **Agents_Workbench** and verify which local sources you want connected in the sidebar.
3. **Inspect recent work**: Open **Recent Work (`最近工作`)**, pick an entry, and click **View result (`看结果`)** to read its summary or linked preview.

## Data scope & known limitations

- **Local aggregation, not a replacement client**: You keep working inside each original AI app; Agents_Workbench indexes readable local records from registered sources. It also provides Projects (`我的项目`), Unfiled Sessions (`待整理会话`), and Scheduled & Background records (`定时与后台`).
- **Preview depth depends on each source**: Full transcripts, images, or complete step logs are shown only when readable from the source and are not guaranteed for every item.
- **Status signals are independent**: Running (`运行中`), read, and unread convey distinct states. Manual read/unread marks stay local to the workbench. A recent timestamp does not imply completion, and if a source stops reporting, only historical records may remain.
- **ClawChat privacy boundary**: Only connected work groups are read locally; private/direct messages are excluded.
- **Platform & language in v0.1.0**: Verified on Windows x64 with WebView2 only. The desktop UI is in Simplified Chinese; an English UI and non-Windows builds are not included in v0.1.0.
- The Windows installer is unsigned. [Release files and SHA-256](https://github.com/slyn1213/Agents_Workbench/releases/tag/v0.1.0).

## Connect a custom agent

Developers can report workflows from their own tools into Agents_Workbench via the built-in **Local Agent API**:

- **Endpoints**: `GET /v1/workflows/{id}` and `PUT /v1/workflows/{id}`.
- **Per-agent keys**: Create a dedicated key for each agent in the workbench connection view; keys are shown only once at creation time.
- **Address & isolation**: Use the local address and port displayed on the app's connection page. Each agent can access only its own reported records.
- **Scope**: Strictly for local workflow reporting and viewing—no remote job dispatch or generic window deep-linking.

## Acknowledgments

Based on [SessionView](https://github.com/tyql688/sessionview). The source code retains the [MIT license](https://github.com/slyn1213/Agents_Workbench/blob/main/LICENSE) and `Copyright (c) 2026 tyql688`. Third-party names and icons identify supported sources. They belong to their respective owners and are excluded from the code license.

## Build from source

On Windows x64, install Node.js 22.12+, Rust 1.95.0, MSVC C++ Build Tools, the Windows SDK and WebView2. Run these commands from the repository root.

```sh
npm ci
npm test
npm run build
cargo test --locked --lib --manifest-path src-tauri/Cargo.toml
npm run tauri build -- --bundles nsis
```
