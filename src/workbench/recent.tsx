import { agentGroups, agentLayoutKey, loadAgentLayout, type AgentLayout, type Layout } from "./agentGroups";
import { useEffect, useMemo, useRef, useState, type KeyboardEvent } from "react";
import {
  ArrowUpRight,
  ChevronDown,
  ChevronRight,
  FileText,
  MoreHorizontal,
  Check,
  Circle,
  LayoutGrid,
  Layers,
  List,
  LoaderCircle,
} from "lucide-react";
import {
  type OpenChat,
  type Reading,
  type ConversationPreview,
  sourceCount,
  type RecordLine,
  api,
  clock,
  exactDate,
  errorText,
  platforms,
  type Entry,
  type WorkRow,
  type SourceHealth,
} from "./model";
import { AgentIcon } from "./projects";

import { invoke } from "@tauri-apps/api/core";
import { loadMarks, saveMark, isUnread, layoutKey } from "./reading";

function Artwork({ entry }: { entry: string }) {
  const [src, setSrc] = useState("");
  const mount = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    let live = true;
    const observer = new IntersectionObserver(([v]) => {
      if (!v.isIntersecting) return;
      observer.disconnect();
      void invoke<{ kind: string; src: string }>("open_entry", { entryId: entry, copy: false })
        .then((res) => {
          if (live && res.kind === "thumbnail") setSrc(res.src);
        })
        .catch(() => {
          /* The text summary stays visible if a local image is unavailable. */
        });
    });
    if (mount.current) observer.observe(mount.current);
    return () => {
      live = false;
      observer.disconnect();
    };
  }, [entry]);
  return (
    <span className="tile-art" ref={mount}>
      {src && <img alt="产出缩略图" src={src} onError={() => setSrc("")} />}
    </span>
  );
}

function day(ts: number | null) {
  if (!ts) return "工作流说明";
  const when = new Date(ts),
    now = new Date();
  if (now.toDateString() === when.toDateString()) return "今天";
  now.setDate(now.getDate() - 1);
  if (now.toDateString() === when.toDateString()) return "昨天";
  return when.toLocaleDateString("zh-CN", {
    month: "long",
    day: "numeric",
    year: when.getFullYear() === new Date().getFullYear() ? undefined : "numeric",
  });
}

function status(r: WorkRow) {
  const s = r.schedules[0];
  if (s)
    return [s.status, s.delivered ? `${clock(s.delivered)} 已送达` : "", s.execution ?? "暂无运行结果"]
      .filter(Boolean)
      .join(" · ");
  const feedback = r.feedback?.[0];
  if (feedback)
    return [
      feedback.result === "approved" ? "已确认" : feedback.result === "returned" ? "已退回" : "等我确认",
      feedback.note,
    ]
      .filter(Boolean)
      .join(" · ");
  if (r.stepTotal)
    return [`${String(r.stepDone ?? 0)}/${r.stepTotal} 步`, r.activeStep || r.progress?.split(" · ")[0]]
      .filter(Boolean)
      .join(" · ");
  return (
    r.excerpt ||
    r.progress ||
    r.activity?.file?.label ||
    (r.activityType === "工作流" ? "查看流程说明与本地入口" : "未记录具体步骤")
  );
}

function sections(rows: WorkRow[]) {
  const groups = new Map<string, WorkRow[]>();
  for (const row of rows) {
    const name = day(row.updated);
    const prior = groups.get(name);
    if (prior) prior.push(row);
    else groups.set(name, [row]);
  }
  return Array.from(groups, ([label, rows]) => ({ key: label, label, rows }));
}

function gridKeys(e: KeyboardEvent<HTMLElement>) {
  if (
    !(e.target instanceof HTMLElement) ||
    !e.target.matches("[data-row]") ||
    !["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"].includes(e.key)
  )
    return;
  const cards = Array.from(e.currentTarget.querySelectorAll<HTMLElement>("[data-row]"));
  const at = cards.indexOf(e.target);
  if (at < 0) return;
  e.stopPropagation();
  e.preventDefault();
  if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
    cards[at + (e.key === "ArrowLeft" ? -1 : 1)]?.focus();
    return;
  }
  const pos = cards[at].getBoundingClientRect();
  const delta = e.key === "ArrowUp" ? -1 : 1;
  let best: HTMLElement | undefined;
  let score = Number.POSITIVE_INFINITY;
  for (const card of cards) {
    const next = card.getBoundingClientRect();
    const distance = (next.top - pos.top) * delta;
    if (distance <= 1) continue;
    const cost = distance * 10000 + Math.abs(next.left - pos.left);
    if (cost < score) {
      score = cost;
      best = card;
    }
  }
  best?.focus();
}

type Props = {
  loading: boolean;
  failed: boolean;
  layout: Layout;
  setLayout: (layout: Layout) => void;
  searching: boolean;
  rows: WorkRow[];
  total: number;
  sources: string[];
  health: SourceHealth[];
  filter: (source: string) => void;
  more: () => void;
  inspect: (r: WorkRow) => void;
  open: (e: Entry) => void;
  busy: boolean;
  onChat: OpenChat;
  scope: (enabled: boolean) => void;
};

export function Recent({
  loading,
  failed,
  layout,
  setLayout,
  searching,
  rows,
  total,
  health,
  filter,
  sources,
  more,
  inspect,
  open,
  busy,
  scope,
  onChat,
}: Props) {
  const [marks, updateMarks] = useState(loadMarks);
  const grouped = layout === "agent";
  const [agentLayout, setAgentLayout] = useState(loadAgentLayout);
  const tiles = grouped ? agentLayout === "tiles" : layout === "tiles";
  const groups = useMemo(() => (grouped ? agentGroups(rows) : sections(rows)), [grouped, rows]);
  const [expandedGroups, setExpandedGroups] = useState<Set<string>>(new Set());
  const previewSize = 3;
  const compact = grouped && !searching && groups.length > 1;
  const longGroups = compact ? groups.filter((g) => g.rows.length > previewSize) : [];
  const showAll = longGroups.every((g) => expandedGroups.has(g.key));
  function toggleGroup(key: string, button: HTMLButtonElement) {
    if (expandedGroups.has(key)) {
      const section = button.closest(".agent-section");
      const top = board.current?.closest(".canvas")?.getBoundingClientRect().top;
      if (top != null && section && section.getBoundingClientRect().top < top)
        section.scrollIntoView({ block: "start" });
    }
    setExpandedGroups((prev) => {
      const next = new Set(prev);
      if (next.has(key)) next.delete(key);
      else next.add(key);
      return next;
    });
  }
  const [storageError, setStorageError] = useState("");
  const board = useRef<HTMLElement>(null);
  function mark(signal: Reading, unread: boolean) {
    try {
      updateMarks(saveMark(signal, unread));
      setStorageError("");
    } catch {
      setStorageError("无法保存本机阅读状态，请检查存储空间。");
    }
  }
  function changeAgentLayout(next: AgentLayout) {
    if (next === agentLayout) return;
    setAgentLayout(next);
    try {
      localStorage.setItem(agentLayoutKey, next);
      setStorageError("");
    } catch {
      setStorageError("这次分组展示方式无法保存。");
    }
  }
  function changeView(next: Layout) {
    if (next === layout) return;
    const container = board.current?.closest(".canvas");
    const top = container?.getBoundingClientRect().top ?? 0;
    const anchor = Array.from(board.current?.querySelectorAll<HTMLElement>("[data-row]") ?? []).find(
      (el) => el.getBoundingClientRect().bottom > top,
    );
    const before = anchor?.getBoundingClientRect().top;
    if (next === "agent" || grouped) {
      container?.scrollTo(0, 0);
      counter.current++;
      show(null);
    }
    setLayout(next);
    try {
      localStorage.setItem(layoutKey, next);
      setStorageError("");
    } catch {
      setStorageError("这次视图选择无法保存。");
    }
    if (!grouped && next !== "agent" && container && anchor && before != null)
      requestAnimationFrame(() => {
        if (anchor.isConnected && container.scrollTop > 0)
          container.scrollTop += anchor.getBoundingClientRect().top - before;
      });
  }
  const [shown, show] = useState<{
    id: string;
    body: string;
    version?: string;
    records?: RecordLine[];
    conversation?: ConversationPreview;
    updated: number | null;
  } | null>(null);
  const counter = useRef(0);
  const active = useRef<HTMLButtonElement | null>(null);
  const selectedSource = sources.length === 1 ? health.find((h) => h.platform === sources[0]) : undefined;
  const claw = health.find((h) => h.platform === "ClawChat");
  async function preview(row: WorkRow, el: HTMLButtonElement) {
    const id = ++counter.current;
    if (shown?.id === row.id && shown.updated === row.updated && shown.version === row.reading?.version) {
      show(null);
      return;
    }
    active.current = el;
    if (!row.activity) {
      inspect(row);
      return;
    }
    const display = (body: string, records?: RecordLine[], conversation?: ConversationPreview) => {
      if (counter.current === id)
        show({ id: row.id, body, records, conversation, updated: row.updated, version: row.reading?.version });
    };
    display("正在读取本机记录…");
    try {
      const res = await api.open(row.activity.preview.id, false);
      if (counter.current !== id || !el.isConnected) return;
      if (
        row.reading &&
        ((res.kind === "document" && !!res.text.trim()) || (res.kind === "record" && res.records.length > 0))
      )
        mark(row.reading, false);
      if (res.kind === "document") display(res.text, undefined, res.conversation);
      else if (res.kind === "record")
        display(
          res.records.length ? "" : "没有可显示的消息",
          res.records.toSorted((a, b) => b.ts.localeCompare(a.ts)),
        );
      else display("message" in res ? res.message : "请在原应用中查看");
    } catch (e) {
      display(errorText(e));
    }
  }
  return (
    <section
      ref={board}
      className={["recents", tiles ? "gallery" : "vertical", grouped ? "by-agent" : ""].join(" ")}
      aria-label="工作记录"
      onKeyDown={(e) => {
        if (tiles) gridKeys(e);
        if (e.key === "Escape" && shown) {
          e.stopPropagation();
          counter.current++;
          show(null);
          active.current?.focus({ preventScroll: true });
        }
      }}
    >
      <div className="recent-bar line">
        <button type="button" aria-pressed={!sources.length} onClick={() => filter("")}>
          全部
        </button>
        {platforms
          .filter((p) => p !== "Agent API")
          .map((p) => (
            <button key={p} aria-pressed={sources.includes(p)} type="button" onClick={() => filter(p)}>
              <AgentIcon platform={p} size={18} offline={!!health.find((h) => h.platform === p)?.problem} />
              {p === "DeepSeek Harness" ? "DeepSeek" : p}
            </button>
          ))}
        <span className="grow" />
        <fieldset className="view-switch" aria-label="展示方式">
          <button type="button" title="竖列展示" aria-pressed={layout === "list"} onClick={() => changeView("list")}>
            <List size={15} />
            列表
          </button>
          <button
            type="button"
            title="缩略图展示"
            aria-pressed={layout === "tiles"}
            onClick={() => changeView("tiles")}
          >
            <LayoutGrid size={14} />
            缩略图
          </button>
          <button
            type="button"
            title="按 Agent 分组，最近更新在前"
            aria-pressed={grouped}
            onClick={() => changeView("agent")}
          >
            <Layers size={15} />
            Agent
          </button>
        </fieldset>
      </div>
      {storageError && (
        <div className="danger" role="alert">
          {storageError}
        </div>
      )}
      {selectedSource?.enabled && (
        <div className="scope-note source-coverage line between">
          <span>
            {selectedSource.problem ? "上次读取" : "已读取"} {sourceCount(selectedSource)}
          </span>
          <span>
            当前列表 {total} 条 · 已显示 {rows.length} 条
          </span>
        </div>
      )}
      {sources.includes("ClawChat") && claw?.enabled && (
        <div className="scope-note line between">
          <span>
            {claw.groupScope
              ? "已包含本机工作群 · 不含私聊"
              : "默认只显示已登记的项目群。可加入同一工作区的其他工作群，不含私聊。"}
          </span>
          <button className="blue" type="button" disabled={busy} onClick={() => scope(!claw.groupScope)}>
            {claw.groupScope ? "只保留项目群" : "接入其他工作群"}
          </button>
        </div>
      )}
      {rows.length === 0 && !failed && (
        <div className="blank">{loading ? "正在读取本机工作记录…" : "这里暂时没有匹配的记录。"}</div>
      )}
      {grouped && (
        <div className="agent-overview line">
          <fieldset className="agent-layout view-switch" aria-label="Agent 组内展示方式">
            <button
              type="button"
              title="按 Agent 查看详情"
              aria-label="组内详情"
              aria-pressed={!tiles}
              onClick={() => changeAgentLayout("details")}
            >
              <List size={14} />
              详情
            </button>
            <button
              type="button"
              title="按 Agent 查看缩略图"
              aria-label="组内缩略图"
              aria-pressed={tiles}
              onClick={() => changeAgentLayout("tiles")}
            >
              <LayoutGrid size={13} />
              缩略图
            </button>
          </fieldset>
          {rows.length > 0 && (
            <span aria-live="polite">
              {rows.length < total
                ? failed
                  ? "只显示已读取的工作"
                  : "正在加载全部工作…"
                : `${groups.length} 个 Agent · ${total} 条 · 最近更新在前`}
            </span>
          )}
          {!!longGroups.length && (
            <button
              type="button"
              className="blue"
              onClick={() => setExpandedGroups(new Set(showAll ? [] : longGroups.map((g) => g.key)))}
            >
              {showAll ? "全部收起" : "全部展开"}
            </button>
          )}
        </div>
      )}
      {groups.map(({ key, label, rows: entries }) => {
        const canExpand = compact && entries.length > previewSize;
        const full = !canExpand || expandedGroups.has(key);
        const group = full ? entries : entries.slice(0, previewSize);
        const source = entries[0].platforms[0];
        const offline = !!health.find((h) => h.platform === source)?.problem;
        return (
          <div key={key} className={grouped ? "agent-section" : undefined} data-agent={grouped ? key : undefined}>
            {grouped ? (
              <h2 className="agent-title line">
                <AgentIcon platform={source} name={label} size={22} offline={offline} />
                <strong className="ellipsis" title={label}>
                  {label}
                </strong>
                <span>{entries.length} 条</span>
                {offline && <span className="amber">历史快照</span>}
                {canExpand && (
                  <button
                    type="button"
                    className="blue"
                    aria-expanded={full}
                    onClick={(e) => toggleGroup(key, e.currentTarget)}
                  >
                    {full ? "收起" : <>另 {entries.length - previewSize} 条</>}
                    <ChevronDown size={13} />
                  </button>
                )}
              </h2>
            ) : (
              <h2 className="date-line">{label}</h2>
            )}
            <div className="day-work">
              {group.map((row, k) => {
                const start = k === 0,
                  end = k === group.length - 1;
                const platform = row.platforms[0],
                  name = platform === "Agent API" ? row.ownerNames?.[0] || platform : platform;
                const offline = health.some((h) => h.platform === platform && h.problem);
                const link = row.activity?.jump,
                  file = row.activity?.file;
                const expanded =
                  shown?.id === row.id && shown.updated === row.updated && shown.version === row.reading?.version;
                const details = status(row);
                const signal = row.reading;
                const unread = isUnread(signal, marks);
                const running = signal?.running && !offline;
                const labelRead = unread ? "未读，点击标为已读" : "已读，点击标为未读";
                return (
                  <article
                    key={row.id}
                    data-read={unread ? "unread" : "read"}
                    data-running={running ? "yes" : "no"}
                    className={["workline", start ? "first" : "", end ? "last" : "", expanded ? "reading" : ""].join(
                      " ",
                    )}
                    data-project={row.id}
                  >
                    <div className="workline-head">
                      {signal && (
                        <button
                          className="mark-reading"
                          type="button"
                          aria-label={labelRead}
                          title={labelRead}
                          onClick={() => mark(signal, !unread)}
                        >
                          {unread ? <Circle size={8} fill="currentColor" /> : <Check size={13} strokeWidth={2} />}
                        </button>
                      )}
                      <button
                        type="button"
                        className="workline-main"
                        data-row={row.id}
                        aria-expanded={expanded}
                        onClick={(e) => void preview(row, e.currentTarget)}
                      >
                        {tiles && !grouped && <AgentIcon platform={platform} name={name} size={27} offline={offline} />}
                        {tiles && !grouped && <span className="tile-source ellipsis">{name}</span>}
                        {tiles && offline && <small className="amber">历史快照</small>}
                        {tiles && running && (
                          <span className="live-badge">
                            <LoaderCircle size={12} />
                            运行中
                          </span>
                        )}
                        <time title={exactDate(row.updated)}>
                          {grouped && row.updated ? (
                            <>
                              <span>{day(row.updated)}</span>
                              {clock(row.updated)}
                            </>
                          ) : row.updated ? (
                            clock(row.updated)
                          ) : (
                            "—"
                          )}
                        </time>
                        {!tiles && !grouped && (
                          <AgentIcon platform={platform} name={name} size={29} offline={offline} />
                        )}
                        <span className="workline-text">
                          <span className="line">
                            <strong className="ellipsis" title={row.title}>
                              {row.title}
                            </strong>
                            {!tiles && !grouped && <small className="ellipsis">{name}</small>}
                            {!tiles && running && (
                              <span className="live-badge">
                                <LoaderCircle size={12} />
                                运行中
                              </span>
                            )}
                            {!tiles && offline && <small className="amber">历史快照</small>}
                          </span>
                          {tiles && signal?.artwork && <Artwork key={signal.version} entry={signal.artwork} />}
                          <span className="hint ellipsis" title={details}>
                            {row.project !== row.title &&
                            row.project !== "Codex 会话" &&
                            row.project !== "Antigravity 会话" &&
                            row.project !== "工作流"
                              ? `${row.project} · `
                              : ""}
                            {details}
                          </span>
                        </span>
                        <span className="blue line">
                          {expanded
                            ? "收起"
                            : row.activityType === "工作流"
                              ? "看步骤"
                              : platform === "ClawChat"
                                ? "看记录"
                                : "看结果"}
                          {expanded ? <ChevronDown size={13} /> : <ChevronRight size={13} />}
                        </span>
                      </button>
                      {link && (
                        <button type="button" className="resume" disabled={busy} onClick={() => open(link)}>
                          {link.label}
                          <ArrowUpRight size={14} />
                        </button>
                      )}
                      <button
                        type="button"
                        className="row-more"
                        title="详情、原件与归属"
                        aria-label={`详情 · ${row.title}`}
                        onClick={() => inspect(row)}
                      >
                        <MoreHorizontal size={16} />
                      </button>
                    </div>
                    {expanded && (
                      <div className="reply" aria-live="polite">
                        <section className="reply-text" aria-label="工作结果">
                          {shown.conversation && (
                            <div className="ag-line">
                              <strong>会话摘要</strong>
                              <span>{shown.conversation.status}</span>
                              {shown.conversation.updated && <time>{exactDate(shown.conversation.updated)}</time>}
                            </div>
                          )}
                          {shown.body}
                          {shown.conversation?.children.map((child) => (
                            <details className="ag-child" key={child.id}>
                              <summary>
                                <strong>{child.title}</strong> <span>{child.status}</span>
                              </summary>
                              <div className="ag-line">
                                <span>子会话 #{child.id.slice(-8)}</span>
                                {child.updated && <time>{exactDate(child.updated)}</time>}
                                {child.folder?.available && (
                                  <button
                                    type="button"
                                    className="blue"
                                    disabled={busy}
                                    onClick={() => child.folder && open(child.folder)}
                                  >
                                    打开子会话目录
                                  </button>
                                )}
                              </div>
                              {child.preview || "本机未记录这条子会话的摘要。"}
                            </details>
                          ))}
                          {shown.records?.map((record) => {
                            return (
                              <div key={record.id} className="group-post">
                                <div className="inline">
                                  <strong>{record.name}</strong>
                                  <small>{exactDate(Date.parse(record.ts))}</small>
                                </div>
                                {record.text}
                              </div>
                            );
                          })}
                        </section>
                        <div className="inline">
                          {file && (
                            <button type="button" className="blue" onClick={() => open(file)}>
                              <FileText size={13} />
                              {file.label}
                            </button>
                          )}
                          {row.directory?.available && (
                            <button type="button" className="blue" onClick={() => row.directory && open(row.directory)}>
                              打开目录
                            </button>
                          )}
                          <button type="button" className="blue" onClick={() => inspect(row)}>
                            详情与原件 ›
                          </button>
                        </div>
                      </div>
                    )}
                  </article>
                );
              })}
            </div>
          </div>
        );
      })}
      {!grouped && rows.length < total && (
        <button type="button" className="blue load-work" onClick={more}>
          查看更早的工作
        </button>
      )}
    </section>
  );
}
