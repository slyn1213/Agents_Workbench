'use strict';

(function () {
  const cfg = Object.assign(
    {
      githubOwner: '',
      githubRepo: 'Agents_Workbench',
      releaseTag: 'v0.1.0',
      releaseAssetName: '',
      defaultBranch: 'main',
      defaultLang: 'auto',
      defaultTheme: 'light'
    },
    window.AGENTS_WORKBENCH_CONFIG || {}
  );

  const I18N = {
    zh: {
      pageTitle: '我的工作台 · Agents_Workbench — 在一个窗口里看清 AI 助手的近期进展',
      pageDesc:
        '刚才哪个助手做到了哪一步？Agents_Workbench（我的工作台）将多个本机 AI 助手的可读工作进展汇总到同一 Windows 桌面窗口，先预览结果，需要时回到原对话接着做。',
      a11y: {
        skip: '跳到正文',
        themeToggle: '切换浅色或深色外观'
      },
      brand: {
        name: '我的工作台 · Agents_Workbench',
        cnPrefix: '我的工作台 · '
      },
      common: {
        copy: '复制',
        copied: '已复制到剪贴板',
        copyFail: '浏览器阻止了剪贴板访问，请手动复制',
        repoPending: '请查看下方安装说明'
      },
      nav: {
        preview: '界面预览',
        views: '两层视图',
        sources: '来源支持',
        setup: '首次使用',
        api: '本机 API',
        limits: '边界与致谢',
        faq: '常见问题',
        start: '开始使用'
      },
      hero: {
        metaLocal: '本机索引 · 简体中文界面',
        titleLine1: '刚才哪个助手做到了哪一步？',
        titleLine2: '在一个窗口里看清进展',
        subtitle:
          '上午让一个助手查问题，下午换另一个改设计，晚上只记得“好像有人做完了”。我的工作台把多个本机 AI 助手的可读记录汇到同一个桌面窗口里：先看摘要与结果，需要继续讨论时再回到支持的原应用。',
        ctaStart: '安装与首次使用',
        ctaDownload: `下载 ${cfg.releaseTag} (Windows x64)`,
        ctaSources: '查看 5 个来源 + 本机 API',
        ctaApi: '接入自有 Agent'
      },
      preview: {
        tabTiles: 'Agent · 缩略图',
        tabDetail: 'Agent · 详情',
        tabRecent: '最近工作 · 列表',
        tabResult: '看结果 · 展开预览',
        note: '本机 Windows 演示数据截图，右上角可切换浅色 / 深色主题',
        screens: {
          'agent-tiles': {
            title: '最近工作 · Agent → 缩略图',
            caption:
              '按 Agent 分组的缩略图主视图：组与组内记录按最近更新排序，多来源时每组默认展示最近 3 条；Codex 卡片展示「检查工作台的会话预览」与预览缩略图。',
            alt: '我的工作台 Agent 分组缩略图主界面，展示 Antigravity、Codex（检查工作台的会话预览）和 WorkBuddy 卡片',
            badgeLight: '浅色演示 · 1280×800',
            badgeDark: '深色演示 · 1280×800'
          },
          'agent-detail': {
            title: '最近工作 · Agent → 详情',
            caption:
              '在 Agent 分组内切到「详情」视图：保留相同的分组和更新时间顺序，用更高密度的单行条目同时扫视五个来源的进展。',
            alt: '我的工作台 Agent 分组详情视图，紧凑呈现五个来源的工作记录',
            badgeLight: '浅色演示 · 1280×800',
            badgeDark: '深色演示 · 1280×800'
          },
          recent: {
            title: '最近工作 · 按时间列表',
            caption:
              '按更新时间倒序混排所有来源，顶部可按来源筛选或按 Ctrl+K 搜索。15:36 处可发现 Codex 的「检查工作台的会话预览」带有未读蓝点。',
            alt: '浅色模式下的最近工作列表视图，15:36 为 Codex 的检查工作台的会话预览',
            badgeFixed: '浅色样例 · 1280×800'
          },
          result: {
            title: 'Codex · 展开「看结果」预览',
            caption:
              '点击 Codex 卡片上的「看结果」后，按钮变为「收起」，下方直接展开摘要、「查看界面样例」与「详情与原件」入口；需要继续讨论时点击「回到 Codex」。',
            alt: '深色模式下展开 Codex 检查工作台的会话预览后的界面，展示摘要、查看界面样例、详情与原件与回到 Codex 按钮',
            badgeFixed: '深色样例 · 1280×800'
          },
          handoff: {
            title: 'Codex · 「回到 Codex」操作入口',
            caption:
              '看完摘要决定接着做时，点击卡片右下角「回到 Codex」。本示例截图展示到展开结果与跳转入口；有关联会话编号时工作台会请求 Codex 打开对应会话。',
            alt: '深色模式下 Codex 卡片展开结果与回到 Codex 跳转入口',
            badgeFixed: '操作入口提示 · 1280×800'
          }
        }
      },
      walk: {
        s1Title: '在最近工作里发现新回复',
        s1Desc: '15:36 Codex 的「检查工作台的会话预览」亮起未读蓝点。',
        s2Title: '切到 Agent 分组看缩略图',
        s2Desc: '在 Codex 组内扫览摘要与界面缩略图，确认是否需要跟进。',
        s3Title: '点「看结果」展开预览',
        s3Desc: '留在工作台内展开摘要、「查看界面样例」和「详情与原件」。',
        s4Title: '点「回到 Codex」接着做',
        s4Desc: '需要继续讨论时点击卡片右下角入口，请求原应用打开对应会话。'
      },
      views: {
        title: '两层视图切换，保留真实信息密度',
        subtitle:
          '你依然在各自的原应用里与助手协作；我的工作台负责把已登记来源在本机可读的记录聚合在一起，让你按时间或按 Agent 快速回看，不再在多个窗口之间反复切换。',
        p1Meta: '最近工作 · 工作流索引',
        p1Title: '先定分组，再定阅读密度',
        p1Desc:
          '上排在「列表」「缩略图」「Agent」间切换；进入 Agent 分组后，再切换「详情」或「缩略图」。组内切换保留当前展开内容，视图选择在本机记住。',
        p2Meta: '运行信号 · 阅读标记',
        p2Title: '运行中、已读、未读互不混淆',
        p2Desc:
          '运行状态与阅读标记分开显示，手动已读/未读标记留在工作台本地。最近更新不代表任务已完成；若来源中断，页面可能只保留历史记录。',
        p3Title: '当前视图快速筛选与检索',
        p3Desc:
          '按 Ctrl+K 搜索当前视图里的工作、步骤或助手。多来源浏览时每组默认显示最近 3 条并可展开；筛单一来源或搜索时直接列出全部匹配结果。',
        p4Meta: '我的项目 · 待整理 · 定时与后台',
        p4Title: '不止回看最近工作',
        p4Desc:
          '除「最近工作」和「工作流索引」外，侧边栏还提供项目归类、未归属的待整理会话以及定时记录，方便把零散对话整理进长期工作里。',
        layerTitle: '两层切换规则一览',
        layerPill: '最近更新在前 · 未标时间排后',
        l1Tag: '第一层 · 上排主切换',
        l1Opt1: '列表',
        l1Opt2: '缩略图',
        l1Desc: '「最近工作」与「工作流索引」均支持。按日期混排查看列表或缩略图，或一键切到按 Agent 来源分组。',
        l2Tag: '第二层 · Agent 组内切换',
        l2Opt1: '详情',
        l2Opt2: '缩略图',
        l2Desc: '保留相同的 Agent 分组与最近更新排序。多来源时每组默认展示最近 3 条（支持展开）；切换模式不会折叠已打开的结果预览。'
      },
      sources: {
        title: '来源支持与回到原应用',
        subtitle:
          '内置聚合五个本机来源，并提供面向自有助手的本机 Agent API。不同来源的本机数据结构与桌面入口不同，下表把“能看到什么”和“按钮能回到哪里”分开说明。',
        colSource: '来源',
        colSee: '能看到什么',
        colReturn: '按钮能回到哪里',
        rows: [
          {
            name: 'Codex',
            tag: '支持会话定位',
            direct: true,
            see: '本机会话、可读进展与工作流说明。',
            ret: '有会话编号时请求原应用打开该会话；未关联会话的流程只能打开应用。'
          },
          {
            name: 'Antigravity',
            tag: '按主会话核对',
            direct: true,
            see: '本机主会话、摘要和归属它的子会话。',
            ret: 'Windows 端按主会话编号查找并核对（需要登录，依赖可识别的窗口和控件）；子会话回到所属主对话。'
          },
          {
            name: 'WorkBuddy',
            tag: '支持有效会话定位',
            direct: true,
            see: '本机工作记录、已记录步骤与定时信息。',
            ret: '有效会话编号可交给客户端打开；定时记录未必关联会话。'
          },
          {
            name: 'ClawChat',
            tag: '仅已接入工作群',
            direct: false,
            see: '已接入工作群的本机群记录，不含私聊内容。',
            ret: '已登记的特定项目群可尝试定位，其他群通常只能打开应用；不会把一个群里每项工作自动拆成独立任务。'
          },
          {
            name: 'DeepSeek Harness',
            tag: '打开应用',
            direct: false,
            see: '本机会话、轮次或摘要。',
            ret: '打开应用，暂不承诺定位到具体对话。'
          },
          {
            name: '自有 Agent（本机接口）',
            tag: 'Local Agent API',
            direct: false,
            see: '助手通过本机接口上报的工作流。',
            ret: '在工作台内查看上报内容；接口不提供远程派工或通用跳转。'
          }
        ]
      },
      setup: {
        title: 'Windows 首次使用三步与适用环境',
        subtitle: '面向 Windows x64 桌面环境，采用 Tauri、React、Rust 与本机 SQLite 索引构建，支持浅色与深色外观切换。',
        s1Title: '准备 Windows x64 与 WebView2',
        s1Desc: '确认电脑为 Windows x64，已装好 Microsoft Edge WebView2。下载 v0.1.0 安装包，核对发布页上的 SHA-256 后运行。',
        s2Title: '启动并确认本机来源',
        s2Desc: '打开「我的工作台」，在左下角来源区核对已登记的本机来源。应用只读取已接入来源在本机可读的记录。',
        s2Rule: '本机 SQLite 索引 · 简体中文界面',
        s3Title: '打开「最近工作」看结果',
        s3Desc: '进入「最近工作」，可按时间或 Agent 分组查看进展，点击任意一条记录的「看结果」先读摘要，需要继续时再回到原应用。',
        s3Rule: 'Ctrl+K 搜索 · 浅色 / 深色切换',
        envTitle: '已验证运行环境',
        env1: '操作系统：Windows x64，需具备 Microsoft Edge WebView2。',
        env2: '技术栈：Tauri、React、Rust 与本机 SQLite 索引。',
        env3: '界面语言：v0.1.0 提供简体中文桌面界面，支持浅色与深色外观切换。',
        buildTitle: 'v0.1.0 发行与安全提示',
        build1: 'Windows x64 安装包未签名。请在 GitHub 发布页核对文件名和 SHA-256 校验值。',
        build2: '文档不提供虚构下载链接，也不会引导用户绕过操作系统安全提示。',
        build3: '不建议将本机数据库、个人会话记录或密钥文件上传到公开仓库或 Issue。'
      },
      api: {
        title: '开发者入口：本机 Agent API',
        pill: '自有 Agent 本地接入',
        desc: '如果你有自己编写的 AI 助手，可以通过内置的本机 Agent API 把工作流进展上报进同一个工作台窗口，与内置来源一起集中回看。',
        r1Title: '单助手独立密钥',
        r1Desc: '在应用接入页为每个助手单独创建密钥，密钥仅在创建时可见一次。',
        r2Title: '地址与端口以接入页为准',
        r2Desc: '实际监听地址与端口请在工作台接入页查看，页面不硬编码本机端口或示例密钥。',
        r3Title: '按助手隔离记录',
        r3Desc: '同一个助手只能读取和更新自己上报的工作流记录，互不越权访问。',
        r4Title: '明确的能力边界',
        r4Desc: '仅用于本机工作流上报与查看，不提供远程派工，也不提供通用外部应用跳转。'
      },
      limits: {
        title: '数据范围与已知限制',
        l1: '工作台汇总已登记来源在本机可读的记录，不替代原应用内的对话与编辑。',
        l2: '预览深度取决于各来源可读内容，不能保证每一条记录都包含完整正文、图片或全部步骤。',
        l3: '运行中、已读、未读相互独立；手动标记仅保存在工作台；最近更新不代表已完成，来源中断时可能只剩历史记录。',
        l4: 'ClawChat 仅读取已接入工作群的本机群记录，不含私聊内容，也不会把同一群内的多项工作自动拆成独立任务。',
        l5: 'v0.1.0 仅面向已验证的 Windows x64（需 WebView2）环境，提供简体中文界面；暂不含英文界面或其他平台版本。'
      },
      ack: {
        title: '上游致谢与许可说明',
        pill: '保留上游署名',
        p1: '本项目基于 SessionView 修改。上游 LICENSE 标注为 MIT 与 Copyright (c) 2026 tyql688。本项目完整保留上游署名与许可文本。',
        p2: '源码采用 MIT 许可证。第三方名称和图标仅用于标识来源，权利归各自所有者，不在代码许可范围内。',
        upstream: '上游项目 SessionView ↗',
        repo: '查看安装步骤'
      },
      faq: {
        title: '常见问题',
        items: [
          {
            q: '软件有英文界面或 macOS / Linux 版本吗？',
            a: 'v0.1.0 仅面向已验证的 Windows x64（需 Microsoft Edge WebView2）环境，桌面界面目前为简体中文。英文说明页仅用于介绍产品与解释控件，不代表英文界面已上线。'
          },
          {
            q: '列表里显示「最近更新」，是不是说明助手已经做完了？',
            a: '不是。「运行中」、已读、未读是相互独立的信息：最近有更新只表示有新记录写入，不代表任务已经完成；如果某个来源中断，工作台里可能只保留历史记录。'
          },
          {
            q: '接入 ClawChat 会读取我的私聊记录吗？',
            a: '不会。ClawChat 来源仅读取已接入工作群的本机群记录，不含私聊内容，也不会把同一个群里的多项讨论自动拆分成独立任务。'
          },
          {
            q: '为什么不同来源的「回到原应用」行为不一样？',
            a: '每个桌面应用开放的会话编号与窗口定位能力不同。例如 Codex 和 WorkBuddy 具备有效会话编号时可请求打开对应会话；Antigravity 在 Windows 端按主会话编号查找核对且需登录与可识别控件；DeepSeek Harness 目前仅打开应用，暂不承诺定位到具体对话。'
          },
          {
            q: '本机 Agent API 能用来给其他助手远程派发任务吗？',
            a: '不能。本机 Agent API（GET / PUT /v1/workflows/{id}）仅用于自有助手向工作台上报并查看自己的工作流，不支持远程派工，也不提供通用外部应用跳转。'
          },
          {
            q: '页面截图里的任务条数和时间是实测性能数据吗？',
            a: '不是。所有截图均来自隔离的演示数据，由本机 Windows 程序渲染，图中的计数、时间与业务内容仅用于界面展示。'
          }
        ]
      },
      footer: {
        releases: '发布说明',
        langSwitch: 'English',
        copy: '基于 SessionView (MIT, Copyright (c) 2026 tyql688) 修改 · 示例界面数据仅用于展示，不代表性能或采用率证明'
      }
    },
    en: {
      pageTitle: 'Agents_Workbench — Pick up where you left off across AI agents',
      pageDesc:
        'Check recent work across multiple local AI agents in one Windows x64 desktop window, preview results inline, and reopen supported conversations.',
      a11y: {
        skip: 'Skip to content',
        themeToggle: 'Switch light or dark theme'
      },
      brand: {
        name: 'Agents_Workbench',
        cnPrefix: ''
      },
      common: {
        copy: 'Copy',
        copied: 'Copied to clipboard',
        copyFail: 'Clipboard access blocked — please copy manually',
        repoPending: 'See installation instructions below'
      },
      nav: {
        preview: 'Preview',
        views: 'Views',
        sources: 'Sources',
        setup: 'Get Started',
        api: 'Local API',
        limits: 'Limits',
        faq: 'FAQ',
        start: 'Get Started'
      },
      hero: {
        metaLocal: 'Local SQLite index · Chinese UI',
        titleLine1: 'Pick up where you left off',
        titleLine2: 'across AI agents.',
        subtitle:
          'Ask one assistant to debug in the morning and another to revise a design in the afternoon—by evening it is hard to recall who finished what. Agents_Workbench pulls readable local records into one Windows desktop window so you can preview results and reopen supported threads.',
        ctaStart: 'Get started (Windows x64)',
        ctaDownload: `Download ${cfg.releaseTag} (Windows x64)`,
        ctaSources: 'Explore 5 sources + Local API',
        ctaApi: 'Connect a custom agent'
      },
      preview: {
        tabTiles: 'Agent · Thumbnails',
        tabDetail: 'Agent · Detail',
        tabRecent: 'Recent Work · List',
        tabResult: 'View Result · Expanded',
        note: 'Real Windows screenshots (Simplified Chinese UI, isolated demo data). Toggle light/dark above.',
        screens: {
          'agent-tiles': {
            title: 'Recent Work (最近工作) · Agent → Thumbnails (缩略图)',
            caption:
              'Agent thumbnail view groups work by assistant, sorted by most recent update (latest 3 per group when viewing multiple sources). Under Codex, “检查工作台的会话预览” (Inspect workbench session preview) displays its inline thumbnail.',
            alt: 'Agents_Workbench Agent thumbnail view showing grouped cards for Antigravity, Codex (Inspect workbench session preview), and WorkBuddy',
            badgeLight: 'Light · Chinese UI · 1280×800',
            badgeDark: 'Dark · Chinese UI · 1280×800'
          },
          'agent-detail': {
            title: 'Recent Work (最近工作) · Agent → Detail (详情)',
            caption:
              'Switch to Detail (详情) inside Agent view for higher row density across all five sources while keeping the same grouping and recency order.',
            alt: 'Agents_Workbench Agent detail view showing compact grouped rows for all five connected sources',
            badgeLight: 'Light · Chinese UI · 1280×800',
            badgeDark: 'Dark · Chinese UI · 1280×800'
          },
          recent: {
            title: 'Recent Work (最近工作) · Chronological List (列表)',
            caption:
              'Mixed timeline newest-first across all sources with Ctrl+K search and source filter pills. At 15:36, Codex has an unread blue dot on “检查工作台的会话预览” (Inspect workbench session preview).',
            alt: 'Agents_Workbench Recent Work chronological list view in light mode showing the 15:36 Codex item',
            badgeFixed: 'Light capture · Chinese UI · 1280×800'
          },
          result: {
            title: 'Codex · Expanded “View result” (看结果) panel',
            caption:
              'Clicking View result (看结果) toggles the button to Collapse (收起) and opens the summary alongside View UI sample (查看界面样例) and Details & source (详情与原件) inline.',
            alt: 'Dark-mode screenshot of the expanded Codex card for Inspect workbench session preview showing Collapse, Back to Codex, summary, and source links',
            badgeFixed: 'Dark capture · Chinese UI · 1280×800'
          },
          handoff: {
            title: 'Codex · “Back to Codex” (回到 Codex) action entry',
            caption:
              'Ready to continue? Click Back to Codex (回到 Codex) next to Collapse (收起). The screenshot captures the handoff button before leaving the workbench; with a linked session ID, Agents_Workbench asks Codex to open that thread.',
            alt: 'Dark-mode Codex card highlighting the Back to Codex handoff button beside Collapse',
            badgeFixed: 'Handoff entry · Chinese UI · 1280×800'
          }
        }
      },
      walk: {
        s1Title: 'Spot a new reply in Recent Work',
        s1Desc: 'At 15:36, Codex’s “检查工作台的会话预览” shows an unread blue dot.',
        s2Title: 'Switch to Agent thumbnails',
        s2Desc: 'Scan the Codex card summary and inline UI preview without opening the app.',
        s3Title: 'Click View result (看结果)',
        s3Desc: 'Expand the summary, UI sample link, and Details & source right below the card.',
        s4Title: 'Click Back to Codex (回到 Codex)',
        s4Desc: 'When you want to keep going, use the handoff button to reopen the supported thread.'
      },
      views: {
        title: 'Two-layer view switching with real desktop density',
        subtitle:
          'You keep working inside your original AI apps. Agents_Workbench indexes readable local records from connected sources so you can review by recency or by agent without app-hopping.',
        p1Meta: 'Recent Work · Workflow Index',
        p1Title: 'Choose grouping first, density second',
        p1Desc:
          'Switch between List (列表), Thumbnails (缩略图), and Agent at the top; inside Agent view, switch between Detail (详情) and Thumbnails (缩略图). Expanded previews stay open and view choices persist locally.',
        p2Meta: 'Running · Read · Unread',
        p2Title: 'Distinct running and reading signals',
        p2Desc:
          'Running (运行中), read, and unread are tracked separately. Manual read/unread marks stay local. A recent timestamp does not guarantee completion, and interrupted sources may only show historical records.',
        p3Title: 'Fast filtering with Ctrl+K',
        p3Desc:
          'Search titles, steps, or agents within the current view. Multi-source groups default to the latest 3 items with expand controls; filtering one source or searching displays all matching items.',
        p4Meta: 'Projects · Unfiled · Scheduled',
        p4Title: 'More than a chronological feed',
        p4Desc:
          'Alongside Recent Work (最近工作) and Workflow Index (工作流索引), the sidebar includes Projects (我的项目), Unfiled Sessions (待整理会话), and Scheduled & Background records (定时与后台).',
        layerTitle: 'How the two-layer switcher works',
        layerPill: 'Most recent first · Undated last',
        l1Tag: 'Layer 1 · Top-level view',
        l1Opt1: 'List (列表)',
        l1Opt2: 'Thumbnails (缩略图)',
        l1Desc: 'Available in both Recent Work and Workflow Index. Browse chronologically or group by connected agent.',
        l2Tag: 'Layer 2 · Inside Agent groups',
        l2Opt1: 'Detail (详情)',
        l2Opt2: 'Thumbnails (缩略图)',
        l2Desc: 'Preserves agent grouping and recency ordering. Multi-source groups cap at 3 items with expand toggles; toggling views keeps expanded previews open.'
      },
      sources: {
        title: 'Supported sources & where handoff buttons go',
        subtitle:
          'Five built-in local sources plus a local API for custom agents. Because each desktop app exposes different local data and window controls, visibility and return behavior are listed separately.',
        colSource: 'Source',
        colSee: 'What you can see',
        colReturn: 'Where the button returns',
        rows: [
          {
            name: 'Codex',
            tag: 'Session handoff',
            direct: true,
            see: 'Local sessions, readable progress, and workflow notes.',
            ret: 'Requests the Codex app to open the session when a session ID is linked; unlinked workflows open the app only.'
          },
          {
            name: 'Antigravity',
            tag: 'Primary session check',
            direct: true,
            see: 'Local primary sessions, summaries, and child sub-sessions.',
            ret: 'On Windows, locates and verifies by primary session ID (requires sign-in and recognizable window/UI controls); sub-sessions return to their parent conversation.'
          },
          {
            name: 'WorkBuddy',
            tag: 'Client session handoff',
            direct: true,
            see: 'Local work records, logged steps, and scheduled-task info.',
            ret: 'Hands valid session IDs to the WorkBuddy client to open; scheduled records are not always linked to a conversation.'
          },
          {
            name: 'ClawChat',
            tag: 'Connected work groups only',
            direct: false,
            see: 'Local group logs from connected work groups (private/direct chats excluded).',
            ret: 'Attempts to locate registered project groups; other groups usually open the app only. Does not split multiple tasks inside one group into separate items.'
          },
          {
            name: 'DeepSeek Harness',
            tag: 'Opens app only',
            direct: false,
            see: 'Local sessions, turns, or summaries.',
            ret: 'Opens the app; jumping to a specific conversation is not guaranteed yet.'
          },
          {
            name: 'Custom agents (Local API)',
            tag: 'Local Agent API',
            direct: false,
            see: 'Workflows reported by your own agent via the local API.',
            ret: 'View reported content inside Agents_Workbench; the API does not provide remote dispatch or generic app deep-linking.'
          }
        ]
      },
      setup: {
        title: 'Three steps on Windows x64',
        subtitle: 'Desktop app built with Tauri, React, Rust, and a local SQLite index, with light and dark themes (Simplified Chinese UI in v0.1.0).',
        s1Title: 'Prepare Windows x64 + WebView2',
        s1Desc: 'Download the Windows x64 installer. Verify its SHA-256 on the release page before running it. Microsoft Edge WebView2 is required.',
        s2Title: 'Launch and confirm local sources',
        s2Desc: 'Start Agents_Workbench and verify connected local sources in the sidebar. Only readable local records from registered sources are indexed.',
        s2Rule: 'Local SQLite index · Simplified Chinese UI',
        s3Title: 'Open Recent Work and inspect results',
        s3Desc: 'Open Recent Work (最近工作), browse by time or Agent, and click View result (看结果) on any item before jumping back to the source app.',
        s3Rule: 'Ctrl+K search · Light & dark themes',
        envTitle: 'Verified environment',
        env1: 'OS & runtime: Windows x64 with Microsoft Edge WebView2.',
        env2: 'Stack: Tauri, React, Rust, and a local SQLite index.',
        env3: 'App interface: Simplified Chinese UI in v0.1.0, supporting light and dark themes.',
        buildTitle: 'v0.1.0 build & safety notes',
        build1: 'The installer is unsigned. Check the filename and SHA-256 on GitHub Releases.',
        build2: 'No placeholder download links are shipped here, and documentation never instructs users to bypass OS security prompts.',
        build3: 'Do not attach local databases, private conversations, or API keys when filing public issues.'
      },
      api: {
        title: 'For developers: Local Agent API',
        pill: 'Custom agent reporting',
        desc: 'If you build your own AI agents, report their workflows into Agents_Workbench locally so they appear alongside built-in desktop sources.',
        r1Title: 'Dedicated per-agent keys',
        r1Desc: 'Create a separate key for each agent on the workbench connection screen; keys are visible only once at creation time.',
        r2Title: 'Check the app for address & port',
        r2Desc: 'Use the local address and port shown on the app’s connection page—no hardcoded local ports or live keys are published here.',
        r3Title: 'Per-agent record isolation',
        r3Desc: 'Each agent can read and update only its own reported workflow records.',
        r4Title: 'Clear API boundaries',
        r4Desc: 'Designed strictly for local workflow reporting and inspection—no remote task dispatch or generic app jumping.'
      },
      limits: {
        title: 'Data scope & known limitations',
        l1: 'Aggregates readable local records from registered sources; does not replace chatting or editing inside the original apps.',
        l2: 'Preview richness depends on what each source writes locally—full transcripts, images, or complete step logs are not guaranteed for every record.',
        l3: 'Running, read, and unread are independent signals. Manual markers stay local. Recent updates do not guarantee completion, and interrupted sources may leave only historical entries.',
        l4: 'ClawChat reads local logs from connected work groups only; direct/private chats are excluded and multi-topic groups are not auto-split.',
        l5: 'v0.1.0 targets verified Windows x64 (with WebView2) environments with a Simplified Chinese UI. English UI and macOS/Linux builds are not included.'
      },
      ack: {
        title: 'Upstream attribution & license status',
        pill: 'Modified from SessionView',
        p1: 'Agents_Workbench is modified from SessionView (upstream LICENSE specifies MIT and Copyright (c) 2026 tyql688). Upstream attribution and license text are retained.',
        p2: 'The source code is MIT licensed. Third-party names and icons identify sources, belong to their respective owners and are excluded from the code license.',
        upstream: 'Upstream SessionView ↗',
        repo: 'View getting started'
      },
      faq: {
        title: 'Frequently asked questions',
        items: [
          {
            q: 'Does v0.1.0 include an English interface or macOS / Linux builds?',
            a: 'No. v0.1.0 is verified on Windows x64 with WebView2 and ships with a Simplified Chinese UI. This English page explains the product and translates key on-screen controls.'
          },
          {
            q: 'Does a “recently updated” item mean the agent finished the task?',
            a: 'Not necessarily. Running (运行中), read, and unread are distinct signals. A recent timestamp only reflects recent local activity, and if a source stops reporting, only historical records may remain.'
          },
          {
            q: 'Does the ClawChat integration read private direct messages?',
            a: 'No. ClawChat reads local group logs from connected work groups only. Direct/private chats are excluded, and multiple topics inside one group are not automatically split into separate tasks.'
          },
          {
            q: 'Why does the return button behave differently per source?',
            a: 'Each desktop app exposes different session IDs and window hooks. Codex and WorkBuddy can request opening a linked session; Antigravity matches primary session IDs on Windows while signed in with recognizable UI controls; DeepSeek Harness currently opens the app without guaranteeing a specific conversation jump.'
          },
          {
            q: 'Can the Local Agent API dispatch remote jobs to other agents?',
            a: 'No. GET and PUT /v1/workflows/{id} are strictly for custom agents to report and inspect their own local workflows, with per-agent isolation.'
          },
          {
            q: 'Are the item counts and timestamps in the screenshots real benchmarks?',
            a: 'No. All screenshots are rendered by the Windows desktop app using isolated demonstration data and should not be read as performance or adoption metrics.'
          }
        ]
      },
      footer: {
        releases: 'Release Notes',
        langSwitch: '简体中文',
        copy: 'Modified from SessionView (MIT, Copyright (c) 2026 tyql688) · Demo screenshots use isolated sample data'
      }
    }
  };

  let currentLang = 'zh';
  let currentTheme = 'light';
  let currentScreen = 'agent-tiles';
  let toastTimer = null;

  function getByPath(obj, path) {
    return path.split('.').reduce((acc, k) => (acc && acc[k] !== undefined ? acc[k] : undefined), obj);
  }

  function showToast(msg) {
    const el = document.getElementById('toast');
    if (!el) return;
    el.textContent = msg;
    el.hidden = false;
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => {
      el.hidden = true;
    }, 2600);
  }

  function resolveInitialLang() {
    const params = new URLSearchParams(window.location.search);
    const q = params.get('lang');
    if (q === 'en' || q === 'zh') return q;
    if (cfg.defaultLang === 'en' || cfg.defaultLang === 'zh') return cfg.defaultLang;
    const saved = localStorage.getItem('sw_lang');
    if (saved === 'en' || saved === 'zh') return saved;
    return (navigator.language || '').toLowerCase().startsWith('zh') ? 'zh' : 'en';
  }

  function resolveInitialTheme() {
    let saved;
    try { saved = localStorage.getItem('sw_theme'); } catch (_) {}
    if (saved === 'light' || saved === 'dark') return saved;
    if (cfg.defaultTheme === 'dark' || cfg.defaultTheme === 'light') return cfg.defaultTheme;
    return window.matchMedia && window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
  }

  function getScreenAsset(screenKey, theme) {
    if (screenKey === 'agent-tiles') {
      return theme === 'dark'
        ? './images/workbench-agent-tiles-dark.png'
        : './images/workbench-agent-tiles-light.png';
    }
    if (screenKey === 'agent-detail') {
      return theme === 'dark'
        ? './images/workbench-agent-detail-dark.png'
        : './images/workbench-agent-detail-light.png';
    }
    if (screenKey === 'recent') {
      return './images/workbench-recent-light.png';
    }
    // Both 'result' and 'handoff' use the authentic expanded Codex preview screenshot
    return './images/workbench-codex-preview-dark.png';
  }

  function updateStage() {
    const dict = I18N[currentLang];
    const meta = dict.preview.screens[currentScreen] || dict.preview.screens['agent-tiles'];
    const img = document.getElementById('stageImage');
    const titleEl = document.getElementById('stageWindowTitle');
    const pillEl = document.getElementById('stageThemePill');
    const capEl = document.getElementById('stageCaption');
    const badgeEl = document.getElementById('stageCaptionBadge');

    if (img) {
      img.src = getScreenAsset(currentScreen, currentTheme);
      img.alt = meta.alt;
    }
    if (titleEl) titleEl.textContent = meta.title;
    if (capEl) capEl.textContent = meta.caption;

    const badgeText = meta.badgeFixed
      ? meta.badgeFixed
      : currentTheme === 'dark'
        ? meta.badgeDark
        : meta.badgeLight;
    if (pillEl) pillEl.textContent = badgeText;
    if (badgeEl) badgeEl.textContent = currentLang === 'zh' ? '隔离演示数据' : 'Isolated demo data';

    const activeTabKey = currentScreen === 'handoff' ? 'result' : currentScreen;
    document.querySelectorAll('.screen-tab').forEach((btn) => {
      const on = btn.dataset.screen === activeTabKey;
      btn.classList.toggle('on', on);
      btn.setAttribute('aria-selected', on ? 'true' : 'false');
    });

    document.querySelectorAll('.walk-step').forEach((btn) => {
      const on = btn.dataset.walk === currentScreen;
      btn.classList.toggle('on', on);
      btn.setAttribute('aria-pressed', on ? 'true' : 'false');
    });
  }

  function renderCompatTable() {
    const tbody = document.getElementById('compatBody');
    if (!tbody) return;
    const src = I18N[currentLang].sources;
    tbody.innerHTML = '';
    src.rows.forEach((row) => {
      const tr = document.createElement('tr');
      const td1 = document.createElement('td');
      const strong = document.createElement('span');
      strong.className = 'src-name';
      strong.textContent = row.name;
      const badge = document.createElement('span');
      badge.className = 'src-badge' + (row.direct ? ' direct' : '');
      badge.textContent = row.tag;
      td1.appendChild(strong);
      td1.appendChild(badge);

      const td2 = document.createElement('td');
      td2.setAttribute('data-label', src.colSee);
      td2.textContent = row.see;

      const td3 = document.createElement('td');
      td3.setAttribute('data-label', src.colReturn);
      td3.textContent = row.ret;

      tr.append(td1, td2, td3);
      tbody.appendChild(tr);
    });
  }

  function renderFaq() {
    const list = document.getElementById('faqList');
    if (!list) return;
    const items = I18N[currentLang].faq.items;
    list.innerHTML = '';
    items.forEach((item, idx) => {
      const det = document.createElement('details');
      det.className = 'faq-item';
      if (idx === 0) det.open = true;
      const sum = document.createElement('summary');
      sum.textContent = item.q;
      const p = document.createElement('p');
      p.textContent = item.a;
      det.append(sum, p);
      list.appendChild(det);
    });
  }

  function applyConfigLinks() {
    const hasRepo = Boolean(cfg.githubOwner && cfg.githubRepo);
    const repoUrl = hasRepo ? `https://github.com/${cfg.githubOwner}/${cfg.githubRepo}` : '';
    const releaseUrl = hasRepo ? `${repoUrl}/releases/tag/${cfg.releaseTag}` : '';
    const downloadUrl =
      hasRepo && cfg.releaseAssetName
        ? `${repoUrl}/releases/download/${cfg.releaseTag}/${cfg.releaseAssetName}`
        : releaseUrl;

    const tagEls = ['releaseBadgeNav', 'heroTag', 'footerVersion'];
    tagEls.forEach((id) => {
      const el = document.getElementById(id);
      if (el) el.textContent = cfg.releaseTag;
    });

    const navGh = document.getElementById('navGithubBtn');
    const footRepo = document.getElementById('footRepo');
    const footRel = document.getElementById('footReleases');
    const ackRepo = document.getElementById('ackRepoLink');
    const heroDl = document.getElementById('heroDownloadBtn');
    const heroDlLabel = document.getElementById('heroDownloadLabel');

    if (hasRepo) {
      [navGh, footRepo, ackRepo].forEach((a) => {
        if (!a) return;
        a.href = repoUrl;
        a.target = '_blank';
        a.rel = 'noopener';
      });
      if (footRel) {
        footRel.href = releaseUrl;
        footRel.target = '_blank';
        footRel.rel = 'noopener';
      }
      const navDl = document.getElementById('navDownloadBtn');
      if (navDl) {
        navDl.href = downloadUrl;
        navDl.querySelector('span').textContent = currentLang === 'zh' ? '下载' : 'Download';
      }
      if (heroDl && downloadUrl) {
        heroDl.href = downloadUrl;
        heroDl.target = '_blank';
        heroDl.rel = 'noopener';
        if (heroDlLabel) heroDlLabel.textContent = I18N[currentLang].hero.ctaDownload;
      }
    } else {
      [navGh, footRepo, footRel, ackRepo].forEach((a) => {
        if (!a) return;
        a.href = '#setup';
        a.removeAttribute('target');
        a.removeAttribute('rel');
        a.onclick = () => {
          showToast(I18N[currentLang].common.repoPending);
        };
      });
      if (heroDl) {
        heroDl.href = '#setup';
        heroDl.removeAttribute('target');
        heroDl.removeAttribute('rel');
        if (heroDlLabel) heroDlLabel.textContent = I18N[currentLang].hero.ctaStart;
      }
    }
  }

  function applyLang(lang) {
    currentLang = lang === 'en' ? 'en' : 'zh';
    document.documentElement.lang = currentLang === 'zh' ? 'zh-CN' : 'en';
    const dict = I18N[currentLang];
    document.title = dict.pageTitle;
    const descMeta = document.querySelector('meta[name="description"]');
    if (descMeta) descMeta.setAttribute('content', dict.pageDesc);

    document.querySelectorAll('[data-i18n]').forEach((el) => {
      const val = getByPath(dict, el.dataset.i18n);
      if (typeof val === 'string') el.textContent = val;
    });

    const themeBtn = document.getElementById('themeToggle');
    if (themeBtn) themeBtn.setAttribute('aria-label', dict.a11y.themeToggle);

    document.querySelectorAll('.lang-switch button').forEach((btn) => {
      btn.setAttribute('aria-pressed', btn.dataset.lang === currentLang ? 'true' : 'false');
    });
    const footLang = document.getElementById('footerLangBtn');
    if (footLang) footLang.textContent = dict.footer.langSwitch;

    renderCompatTable();
    renderFaq();
    updateStage();
    applyConfigLinks();

    try {
      localStorage.setItem('sw_lang', currentLang);
    } catch (_) {}
  }

  function applyTheme(theme) {
    currentTheme = theme === 'dark' ? 'dark' : 'light';
    document.documentElement.setAttribute('data-theme', currentTheme);
    const metaTheme = document.querySelector('meta[name="theme-color"]');
    if (metaTheme) metaTheme.setAttribute('content', currentTheme === 'dark' ? '#0e1014' : '#ffffff');
    updateStage();
    try {
      localStorage.setItem('sw_theme', currentTheme);
    } catch (_) {}
  }

  function bindEvents() {
    document.querySelectorAll('.lang-switch button').forEach((btn) => {
      btn.addEventListener('click', () => applyLang(btn.dataset.lang));
    });

    const footLang = document.getElementById('footerLangBtn');
    if (footLang) {
      footLang.addEventListener('click', () => applyLang(currentLang === 'zh' ? 'en' : 'zh'));
    }

    const themeToggle = document.getElementById('themeToggle');
    if (themeToggle) {
      themeToggle.addEventListener('click', () => applyTheme(currentTheme === 'light' ? 'dark' : 'light'));
    }

    document.querySelectorAll('.screen-tab').forEach((btn) => {
      btn.addEventListener('click', () => {
        currentScreen = btn.dataset.screen;
        updateStage();
      });
    });

    document.querySelectorAll('.walk-step').forEach((btn) => {
      btn.addEventListener('click', () => {
        currentScreen = btn.dataset.walk;
        updateStage();
      });
    });

    document.querySelectorAll('[data-copy]').forEach((btn) => {
      btn.addEventListener('click', async () => {
        const text = btn.getAttribute('data-copy') || '';
        try {
          await navigator.clipboard.writeText(text);
          showToast(I18N[currentLang].common.copied);
        } catch (_) {
          showToast(I18N[currentLang].common.copyFail);
        }
      });
    });
  }

  function preloadShowcaseImages() {
    [
      './images/workbench-agent-tiles-light.png',
      './images/workbench-agent-tiles-dark.png',
      './images/workbench-agent-detail-light.png',
      './images/workbench-agent-detail-dark.png',
      './images/workbench-recent-light.png',
      './images/workbench-codex-preview-dark.png'
    ].forEach((src) => {
      const im = new Image();
      im.src = src;
    });
  }

  document.addEventListener('DOMContentLoaded', () => {
    bindEvents();
    applyTheme(resolveInitialTheme());
    applyLang(resolveInitialLang());
    preloadShowcaseImages();
  });
})();
