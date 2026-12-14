<p align="center"><strong>简体中文</strong> · <a href="README.md">English</a></p>

<div align="center">
  <img src="docs/mark.svg" alt="我的工作台 Agents_Workbench 图标" width="56" height="56">
  <h1>我的工作台 · Agents_Workbench</h1>
  <p>刚才哪个助手做到了哪一步？<br>在一个窗口里看清各路 AI 助手的近期进展，先看结果，需要时回到原对话接着做。</p>
  <p>v0.1.0 · Windows x64 · <a href="https://slyn1213.github.io/Agents_Workbench/">项目主页</a> · <a href="#安装与首次使用">安装与首次使用</a> · <a href="https://github.com/slyn1213/Agents_Workbench/releases/tag/v0.1.0">发布说明</a></p>
</div>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/workbench-agent-tiles-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="docs/images/workbench-agent-tiles-light.png">
  <img alt="我的工作台 Agents_Workbench 的 Agent 分组缩略图主界面，展示 Antigravity、Codex（检查工作台的会话预览）和 WorkBuddy 的卡片与操作入口" src="docs/images/workbench-agent-tiles-light.png" width="100%">
</picture>

<p align="center"><em>主视图：<strong>最近工作 → Agent 分组 → 缩略图</strong>（随 GitHub 浅色 / 深色主题自动切换）。图中时间、条数与任务内容均为隔离的演示数据。</em></p>

---

## 为什么做这个工具

日常工作里常常同时开着好几个 AI 助手：上午让一个查问题，下午换另一个改设计，到了晚上只隐约记得“好像有人做完了”。想知道刚才做了哪些事、哪一条有新回复、进展到哪一步，往往得挨个打开应用翻聊天记录。

**我的工作台**（Agents_Workbench）把已接入助手的可读本机记录汇总到同一个安静的 Windows 桌面窗口里：

- **一眼看清动向** — 集中查看最近更新、正在运行的任务与尚未阅读的新回复。
- **先在看板看结果** — 直接展开摘要、样例或关联原件，确认值不值得继续跟进。
- **需要时回到原对话** — 从卡片入口切回支持的原应用或对应会话。
- **支持接入自有助手** — 开发者可通过本机 Agent API 把自有工具的进展报进同一工作台。

## 一分钟看懂：跟着一条工作走完

下午回到电脑，几个助手都有了动静。下面沿着 Codex 的 **「检查工作台的会话预览」** 这条示例工作，走一遍完整流程：

### 1. 在「最近工作」里发现新回复

打开 **最近工作** 的 **列表** 视图，所有已接入来源按更新时间混排在一起（最新在前）。未读蓝点、已读勾选和绿色 `运行中` 状态分开呈现。`15:36` 这一条就是 Codex 刚更新的 **「检查工作台的会话预览」**。

<img alt="浅色模式下的最近工作列表视图，按时间倒序展示 Antigravity、Codex、WorkBuddy、ClawChat 和 DeepSeek Harness 的工作记录，其中 15:36 为 Codex 的检查工作台的会话预览" src="docs/images/workbench-recent-light.png" width="100%">

*最近工作 → 列表视图（浅色模式）。按 `Ctrl+K` 可在当前视图中搜索工作、步骤或助手，也可以通过顶部来源标签快速筛选。*

### 2. 两层视图切换，按需调节阅读密度

**最近工作** 和 **工作流索引** 都支持两层视图切换：

1. **上排主切换**：按日期查看 **列表** 或 **缩略图**，也可以切到 **Agent** 分组。
2. **Agent 组内切换**：进入 Agent 后，再选 **详情** 或 **缩略图**，分组方式与时间顺序保持不变。

组与组内记录都优先展示最近更新，未标时间的排在后面。同时查看多个来源时，每个分组默认展示最近 3 条，可点 `另 X 条` 或 `全部展开` 展开更多；筛选单一来源或搜索时直接显示匹配结果。组内切换会保留当前展开的内容，视图偏好也会在本机记住。

<details>
<summary>查看 Agent → 详情视图（浅色 / 深色对比）</summary>

<br>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/workbench-agent-detail-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="docs/images/workbench-agent-detail-light.png">
  <img alt="Agent 分组下的详情视图，按紧凑行列表呈现 Antigravity、Codex、WorkBuddy、ClawChat 和 DeepSeek Harness 五个来源" src="docs/images/workbench-agent-detail-light.png" width="100%">
</picture>

*Agent → 详情视图适合高密度扫视多个来源，保留与缩略图一致的分组与更新时间顺序。*

</details>

### 3. 点「看结果」先在看板里看摘要

在首屏主图的 Codex 缩略图卡片上点击 **「看结果」**，不需要切走窗口，结果摘要和关联入口就会直接在卡片下方展开：

<img alt="深色模式下展开 Codex 检查工作台的会话预览后的局部视图，显示收起、回到 Codex、摘要说明以及查看界面样例和详情与原件入口" src="docs/images/workbench-codex-preview-crop.png" width="100%">

*深色模式下的结果展开局部视图。点击「看结果」后按钮切换为 **「收起」**，下方展示可读摘要，并提供 **「查看界面样例」** 与 **「详情与原件」** 入口。*

### 4. 需要接着聊时回到 Codex

看完摘要决定继续讨论，直接点击卡片右下角的 **「回到 Codex」** 即可。*（上图展示到展开结果与跳转入口；当该条工作关联了有效会话编号时，工作台会请求 Codex 打开对应会话，各来源的具体支持情况见下表。）*

## 来源支持与回到原应用

内置支持五个本机来源，外加面向自有助手的本机 Agent API。不同来源“能看到什么”和“按钮能回到哪里”各有边界：

| 来源 | 能看到什么 | 按钮能回到哪里 |
| --- | --- | --- |
| **Codex** | 本机会话、可读进展与工作流说明 | 有会话编号时请求原应用打开该会话；未关联会话的流程仅打开应用 |
| **Antigravity** | 本机主会话、摘要以及归属它的子会话 | Windows 端按主会话编号查找并核对（需保持登录，依赖可识别的窗口和控件）；子会话回到所属主对话 |
| **WorkBuddy** | 本机工作记录、已记录步骤与定时信息 | 有效会话编号可交给客户端打开；定时记录未必关联会话 |
| **ClawChat** | 已接入工作群的本机群记录，不含私聊内容 | 已登记的特定项目群可尝试定位，其他群通常仅打开应用；不会把一个群里的多项工作自动拆成独立任务 |
| **DeepSeek Harness** | 本机会话、轮次或摘要 | 打开应用，暂不承诺定位到具体对话 |
| **自有 Agent（本机接口）** | 助手通过本机 Agent API 上报的工作流 | 在工作台内查看上报内容；接口不提供远程派工或通用应用跳转 |

## 安装与首次使用

**运行环境**：Windows x64，需具备 Microsoft Edge WebView2。应用基于 Tauri、React、Rust 与本机 SQLite 索引构建，提供简体中文界面并支持浅色 / 深色切换。

1. 在 [v0.1.0 发布页](https://github.com/slyn1213/Agents_Workbench/releases/tag/v0.1.0) 下载 Windows x64 安装包，核对页面所列的 SHA-256 校验值后运行。电脑需装有 Microsoft Edge WebView2。
2. **启动并确认来源**：运行 **Agents_Workbench**，在侧边栏核对已接入的本机来源。
3. **开始查看进展**：打开 **最近工作**，点开任意一条记录的 **「看结果」** 预览摘要与关联原件。

## 数据范围与已知限制

- **先在原应用工作，工作台负责本机汇总**：工作台读取已登记来源在本机可读的记录，`Ctrl+K` 用于搜索当前视图。除「最近工作」和「工作流索引」外，还提供项目归类（`我的项目`）、待整理会话（`待整理会话`）与定时记录（`定时与后台`）。
- **预览内容取决于来源可读范围**：不能保证每一条记录都包含完整正文、图片或全部步骤。
- **运行状态与阅读状态相互独立**：「运行中」、已读、未读属于不同信号。手动阅读标记仅保存在工作台本地；最近有更新不代表任务已完成；若来源中断，页面可能仅保留历史记录。
- **ClawChat 读取边界**：仅汇总已接入工作群的本机群记录，不读取私聊内容。
- **首版平台与语言范围**：当前已验证环境为 Windows x64（需 WebView2），应用仅提供简体中文界面；暂不包含其他操作系统版本或英文界面。
- Windows 安装包未签名。[查看安装包及 SHA-256 校验值](https://github.com/slyn1213/Agents_Workbench/releases/tag/v0.1.0)。

## 开发者入口：接入自有 Agent

如果你希望自己开发的 AI 助手也能把进度同步进工作台，可以直接使用内置的 **本机 Agent API**：

- **接口路径**：`GET /v1/workflows/{id}` 与 `PUT /v1/workflows/{id}`。
- **独立密钥**：在工作台接入页为每个助手单独创建密钥，密钥仅在创建时可见一次。
- **本机地址与隔离**：实际地址与端口以应用接入页显示为准；每个助手只能访问自己上报的记录。
- **能力边界**：用于本机工作流上报与展示，不提供远程派工，也不提供通用外部应用跳转。

## 致谢与许可说明

本项目基于 [SessionView](https://github.com/tyql688/sessionview) 修改。源码沿用 [MIT 许可证](https://github.com/slyn1213/Agents_Workbench/blob/main/LICENSE)，保留上游署名 `Copyright (c) 2026 tyql688`。第三方名称与图标仅用于标识来源，权利归各自所有者，不在代码许可范围内。

## 从源码构建

在 Windows x64 上准备 Node.js 22.12+、Rust 1.95.0、MSVC C++ 生成工具、Windows SDK 和 WebView2。在仓库根目录运行以下命令。

```sh
npm ci
npm test
npm run build
cargo test --locked --lib --manifest-path src-tauri/Cargo.toml
npm run tauri build -- --bundles nsis
```
