import { Copy, FileText, FolderOpen, Folder, X } from "lucide-react";
import { AgentIcon, Decisions, type CardProps } from "./projects";
import { needsMe, reviewsOf, type WorkRow, type ReviewItem, type Schedule } from "./model";
import { useEffect, useState } from "react";
import {
  api,
  categoryOptions,
  errorText,
  exactDate,
  frequency,
  scheduleTime,
  type Entry,
  type OpenChat,
  type Platform,
  type SourceHealth,
  type WorkDetail,
  type WorkSource,
} from "./model";

function Badge({ platform }: { platform: Platform }) {
  return (
    <span className={`platform platform-${platform.toLowerCase()}`}>
      <i aria-hidden="true" />
      {platform}
    </span>
  );
}

interface EntryProps {
  entry: Entry;
  onOpen: (entry: Entry, copy?: boolean) => void;
  onRelocate: (entry: Entry) => void;
  busy: boolean;
}

function EntryRow({ entry, onOpen, onRelocate, busy }: EntryProps) {
  const Icon = entry.kind === "folder" ? FolderOpen : FileText;
  return (
    <div className="entry">
      <div className="entry-actions">
        <span>
          <Icon size={15} />
          {entry.label}
        </span>
        {entry.available ? (
          <>
            <button type="button" disabled={busy} onClick={() => onOpen(entry)}>
              {entry.label}
            </button>
            {entry.path && (
              <button
                type="button"
                title="复制路径"
                aria-label="复制路径"
                disabled={busy}
                onClick={() => onOpen(entry, true)}
              >
                <Copy size={14} />
              </button>
            )}
          </>
        ) : (
          <>
            <span className="danger">目标已失效</span>
            {(entry.id === "wm:design-file" || entry.id === "wm:intake-folder") && (
              <button type="button" onClick={() => onRelocate(entry)}>
                重新定位
              </button>
            )}
          </>
        )}
      </div>
      {entry.path && <code>{entry.path}</code>}
      {entry.available && !entry.verified && <small>可启动 · 窗口落点待核</small>}
    </div>
  );
}

export function ScheduleGrid({ s }: { s: Schedule }) {
  return (
    <div className="schedule-grid">
      <div>
        <small>排期</small>
        {s.status} · {frequency(s.rule)}
        <br />
        {s.next ? `下次 ${exactDate(s.next)}` : scheduleTime(s)}
      </div>
      <div>
        <small>消息送达</small>
        {s.delivered ? exactDate(s.delivered) : "暂无送达记录"}
      </div>
      <div>
        <small>实际运行</small>
        {s.last ? exactDate(s.last) : "暂无运行时间"}
      </div>
      <div>
        <small>执行结果</small>
        {s.execution ?? "暂无结果记录"}
      </div>
    </div>
  );
}
interface Props {
  row: WorkRow;
  item?: ReviewItem;
  detail: WorkDetail | null;
  health: SourceHealth[];
  busy: boolean;
  act: CardProps["act"];
  onClose: () => void;
  onSelect: CardProps["inspect"];
  onChat: OpenChat;
  onOpen: EntryProps["onOpen"];
  onRelocate: EntryProps["onRelocate"];
  onFileReview: (id: string, done: boolean) => void;
  onAttach: (s: WorkSource) => void;
  onEdit: () => void;
  onBind: (s: WorkSource) => void;
  onExport: () => void;
  problem: string;
}
export function Details({
  row,
  item,
  detail,
  health,
  busy,
  act,
  onClose,
  onSelect,
  onChat,
  onOpen,
  onRelocate,
  onFileReview,
  onAttach,
  onEdit,
  onBind,
  onExport,
  problem,
}: Props) {
  const others = reviewsOf(row).filter((i) => i.id !== item?.id);
  const files = item?.platform !== "Agent API";
  return (
    <aside className="inspector" aria-label="核对与详情" tabIndex={-1}>
      <header>
        <AgentIcon platform={item?.platform ?? row.platforms[0]} size={26} />
        <div className="grow">
          <h3 className="ellipsis" title={row.project}>
            {row.project} {item && ` · ${item.title}`}
          </h3>
          <small>
            {item
              ? [item.version, item.opened ? "已核阅" : "未核阅"].filter(Boolean).join(" · ")
              : exactDate(row.updated)}
          </small>
        </div>
        <button type="button" onClick={onClose} aria-label="返回工作台">
          <kbd>Esc</kbd>
          <X size={13} />
        </button>
      </header>
      <div className="insp-body" key={row.id + item?.id}>
        {row.activity?.jump && (
          <button
            className="blue"
            type="button"
            disabled={busy}
            onClick={() => row.activity?.jump && onOpen(row.activity.jump)}
          >
            {row.activity.jump.label} ↗
          </button>
        )}
        {item && (
          <>
            <div className="line between">
              <small>{files ? "当前原件" : "当前反馈"}</small>
              {files && item.available && (
                <button type="button" onClick={() => act(item, "folder")}>
                  <Folder size={13} />
                  打开目录
                </button>
              )}
            </div>
            <div>
              {files ? (
                <>
                  <h3>{item.path?.split(/[\\/]/).at(-1) ?? "原件路径已失效"}</h3>
                  <code>{item.path}</code>
                </>
              ) : (
                <p>{item.note || item.title}</p>
              )}
              <dl className="properties">
                <dt>版本比对</dt>
                <dd>
                  {!item.available
                    ? "原件丢失"
                    : !item.rejected
                      ? "暂无上次退回指纹"
                      : item.rejected === item.digest
                        ? "与上次退回内容一致"
                        : "较上次退回内容已变化"}
                </dd>
                <dt>内容指纹</dt>
                <dd className="mono" title={item.digest ?? ""}>
                  SHA-256 {item.digest?.slice(0, 12) ?? "—"} {item.modified && ` · ${exactDate(item.modified)}`}
                </dd>
                <dt>提交来源</dt>
                <dd>{item.agent ?? item.platform}</dd>
                <dt>决定人</dt>
                <dd>{item.owner}</dd>
                {item.id === "home" && (
                  <>
                    <dt>采用后</dt>
                    <dd>由 Codex 落地前端，需另行交接</dd>
                  </>
                )}
              </dl>
              {item.available && item.opened && (
                <button type="button" onClick={() => act(item, "open")}>
                  重新查看{files ? "原件" : "反馈"}
                </button>
              )}
            </div>
            <p className="tip">
              {item.result === "returned"
                ? "已退回，等待内容变化。"
                : item.result === "approved"
                  ? item.id === "home"
                    ? "已采用。"
                    : "已验收。"
                  : item.opened
                    ? `已核阅 ${item.version}，可在下方记录决定。`
                    : "请先打开当前版本核对。"}
              决定仅记录在本机，同步来源不会覆盖，也不会自动派工。
            </p>
            {others.map((i) => (
              <div key={i.id}>
                <div className="line between">
                  <small>同项目其他事项</small>
                  <button type="button" onClick={() => onSelect(i.id)}>
                    切换核对 ›
                  </button>
                </div>
                <div className="line">
                  <AgentIcon platform={i.platform} size={24} />
                  <div className="grow">
                    {i.title}{" "}
                    <small>
                      {i.version} · {i.opened ? "已核阅" : "未核阅"}
                    </small>
                  </div>
                  {needsMe(i) && !i.opened && <Decisions item={i} act={act} busy={busy} primary={false} />}
                </div>
              </div>
            ))}
            {item.id === "inventory" && item.result !== "approved" && (
              <button
                type="button"
                disabled={busy}
                onClick={() => act(item, item.owner === "我" ? "assign-agent" : "assign-self")}
              >
                {item.owner === "我" ? "改由 Agent 验收" : "改由我验收"}
              </button>
            )}
          </>
        )}
        <h3>来源记录与交接</h3>
        {row.handoffs?.map((h) => (
          <div key={h.requestId}>
            {h.recipient} · {h.version} ·{" "}
            {h.state === "accepted" && h.messageId && h.acceptanceId
              ? "已接手"
              : h.messageId
                ? "已发出，等接手"
                : "尚未核实发送"}
            <code>
              {h.messageId ?? "无发送回执"} {h.acceptanceId}
            </code>
          </div>
        ))}
        <div className="inline">
          <button type="button" onClick={onExport}>
            导出项目记录
          </button>
          {row.id === "workbench" && (
            <>
              <button type="button" onClick={() => onChat("group")}>
                去项目群
              </button>
            </>
          )}
        </div>
        {!!row.branches?.length && (
          <div>
            <small>工作分支</small>
            {row.branches.map((b) => (
              <div key={b.id}>
                <button
                  type="button"
                  className="branch-link"
                  aria-pressed={detail?.id === b.id}
                  onClick={() => onSelect(item?.id, b.id)}
                >
                  <span className="ellipsis">{b.title}</span> ›
                </button>
              </div>
            ))}
          </div>
        )}
        {detail ? (
          <>
            <h3>{detail.title}</h3>
            <p>{detail.progress ?? row.progress}</p>
            <button type="button" onClick={onEdit}>
              修改工作与分类
            </button>
            {detail.actions.map((a) => (
              <div className="tip" key={a.title + a.evidence}>
                {a.title} · {a.evidence}
                {a.entryId && (
                  <button
                    type="button"
                    disabled={!a.opened}
                    onClick={() => {
                      if (a.entryId) onFileReview(a.entryId, true);
                    }}
                  >
                    确认已审阅本版
                  </button>
                )}
              </div>
            ))}
            <h3>来源与入口</h3>
            {detail.sources.map((source) => (
              <div className="source-card" key={source.id}>
                <div className="source-heading">
                  <Badge platform={source.platform} />
                  <button type="button" className="minor" onClick={() => onAttach(source)}>
                    关联产出文件
                  </button>
                  {!source.schedule && (
                    <button type="button" className="minor" onClick={() => onBind(source)}>
                      调整归属
                    </button>
                  )}
                </div>
                <p>{source.title}</p>
                {!!source.steps?.length && (
                  <details open>
                    <summary>执行步骤 · {source.steps.length}</summary>
                    <ol className="agent-steps">
                      {source.steps.map((step, index) => (
                        <li key={String(index) + step.title}>
                          <span>{step.title}</span>
                          <small>{step.status}</small>
                        </li>
                      ))}
                    </ol>
                  </details>
                )}
                {!source.schedule && (source.platform === "WorkBuddy" || source.platform === "DeepSeek Harness") && (
                  <small>可在 {source.platform} 中搜索此标题，继续原会话。</small>
                )}
                {source.owner && <p>负责 Agent · {source.owner}</p>}
                {source.updated && <small>更新于 {exactDate(source.updated)}</small>}
                {source.tags.length > 0 && <p className="muted">{source.tags.join(" · ")}</p>}
                {source.platform === "Antigravity" && (
                  <p className="muted">按会话编号回到原对话。子会话可在所属主对话中查看。</p>
                )}
                {source.platform === "ClawChat" && (
                  <div className="inline">
                    {!source.entries.some((entry) => entry.id === "wm:group:client") && (
                      <button type="button" disabled={busy} onClick={() => onChat("group")}>
                        去 ClawChat 项目群
                      </button>
                    )}
                  </div>
                )}
                {source.entries.length === 0 && <p className="muted">暂无已登记入口。</p>}
                {source.entries.map((entry) => (
                  <EntryRow key={entry.id} entry={entry} onOpen={onOpen} onRelocate={onRelocate} busy={busy} />
                ))}
                {source.entries
                  .filter(
                    (entry) =>
                      entry.id.startsWith("artifact:") &&
                      entry.available &&
                      !detail.actions.some((action) => action.entryId === entry.id),
                  )
                  .map((entry) => (
                    <button type="button" key={entry.id} onClick={() => onFileReview(entry.id, false)}>
                      列入待审 · {entry.label.replace("打开产出 · ", "")}
                    </button>
                  ))}
                {source.schedule && (
                  <div className="schedule">
                    <p>{source.schedule.prompt || "任务说明未登记"}</p>
                    <ScheduleGrid s={{ ...source.schedule, delivered: source.delivered }} />

                    {source.schedule.target && <small>目标会话 · {source.schedule.target}</small>}

                    {source.schedule.rule && <code>{source.schedule.rule}</code>}
                  </div>
                )}
                <small>
                  最近同步 · {exactDate(health.find((row) => row.platform === source.platform)?.lastSuccess)}
                </small>
              </div>
            ))}
          </>
        ) : (
          <p>{problem || "正在读取来源…"}</p>
        )}
      </div>
      {item && (
        <footer className="line between">
          {files && (
            <button type="button" onClick={() => act(item, "locate")}>
              重定位原件
            </button>
          )}
          <Decisions item={item} act={act} busy={busy} full />
        </footer>
      )}
    </aside>
  );
}
interface WorkFormProps {
  detail: WorkDetail;
  done: () => void;
}

export function WorkForm({ detail, done }: WorkFormProps) {
  const [problem, setProblem] = useState("");
  const [pending, setPending] = useState(false);
  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        const data = new FormData(event.currentTarget);
        setPending(true);
        void api
          .edit(detail.id, {
            project: String(data.get("project")),
            title: String(data.get("title")),
            category: String(data.get("category")),
            aliases: String(data.get("aliases")),
          })
          .then(done, (error) => {
            setProblem(errorText(error));
            setPending(false);
          });
      }}
    >
      <label>
        项目名
        <input name="project" defaultValue={detail.project} maxLength={140} required />
      </label>
      <label>
        支线名
        <input name="title" defaultValue={detail.title} maxLength={140} required />
      </label>
      <label>
        主类别
        <select name="category" defaultValue={detail.category}>
          {categoryOptions.map(([id, text]) => (
            <option value={id} key={id}>
              {text}
            </option>
          ))}
        </select>
      </label>
      <label>
        别名
        <input name="aliases" defaultValue={detail.aliases} maxLength={500} />
      </label>
      {problem && (
        <p className="danger" role="alert">
          {problem}
        </p>
      )}
      <button type="submit" className="primary" disabled={pending}>
        保存修改
      </button>
    </form>
  );
}

interface BindingFormProps {
  source: WorkSource;
  detail: WorkDetail;
  done: () => void;
}

export function BindingForm({ source, detail, done }: BindingFormProps) {
  const [mode, setMode] = useState("existing");
  const [targets, setTargets] = useState<Pick<WorkDetail, "id" | "title" | "project">[]>([]);
  const [search, setSearch] = useState("");
  useEffect(() => {
    if (mode !== "existing") return;
    let active = true;
    void api.projects(search, { view: "all", platforms: [], owner: "", tag: "" }).then(
      (list) => {
        if (active)
          setTargets(
            list.rows.flatMap((project) => {
              const branch = project.branches?.find((b) => b.id.startsWith("codex:project:")) ?? project.branches?.[0];
              return branch && branch.id !== detail.id
                ? [{ id: branch.id, title: project.project, project: project.project }]
                : [];
            }),
          );
      },
      (error) => {
        if (active) setProblem(errorText(error));
      },
    );
    return () => {
      active = false;
    };
  }, [search, mode, detail.id]);
  const [problem, setProblem] = useState("");
  const [pending, setPending] = useState(false);
  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        const form = new FormData(event.currentTarget);
        setPending(true);
        const operation =
          mode === "existing"
            ? api.bind(source.id, String(form.get("target")))
            : mode === "new"
              ? api.addBranch(source.id, String(form.get("title")), String(form.get("category")))
              : api.unlink(source.id);
        void operation.then(done, (error) => {
          setProblem(errorText(error));
          setPending(false);
        });
      }}
    >
      <p className="muted">{source.title}</p>
      <label>
        归属操作
        <select value={mode} onChange={(event) => setMode(event.target.value)}>
          <option value="existing">归入已有项目</option>
          <option value="new">建立新项目</option>
          {source.bound && <option value="unlink">解除关联</option>}
        </select>
      </label>
      {mode === "existing" && (
        <>
          <label>
            搜索目标工作
            <input
              placeholder="按项目名搜索"
              value={search}
              onChange={(event) => {
                setTargets([]);
                setSearch(event.target.value);
              }}
            />
          </label>
          <label>
            目标工作
            <select name="target" required>
              <option value="">请选择</option>
              {targets.map((row) => (
                <option key={row.id} value={row.id}>
                  {row.project}
                </option>
              ))}
            </select>
          </label>
        </>
      )}
      {mode === "new" && (
        <>
          <label>
            新项目名称
            <input name="title" maxLength={140} required />
          </label>
          <label>
            主类别
            <select name="category" defaultValue={detail.category}>
              {categoryOptions.map(([id, text]) => (
                <option value={id} key={id}>
                  {text}
                </option>
              ))}
            </select>
          </label>
        </>
      )}
      {mode === "unlink" && <p>解除后，原平台记录仍保留。</p>}
      {problem && (
        <p className="danger" role="alert">
          {problem}
        </p>
      )}
      <button type="submit" className="primary" disabled={pending}>
        确认归属
      </button>
    </form>
  );
}
