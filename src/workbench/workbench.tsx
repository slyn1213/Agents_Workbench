import { Recent } from "./recent";
import { loadLayout, pageLimitForView } from "./agentGroups";
import "./recent.css";
import { useCallback, type ReactNode, useEffect, useState, useRef, useLayoutEffect } from "react";
import {
  LayoutGrid,
  Layers,
  Workflow,
  Clock3,
  Inbox,
  Search,
  Sun,
  Moon,
  RefreshCw,
  X,
  Menu,
  ChevronDown,
  Plus,
  Undo2,
} from "lucide-react";
import { AgentAccess, SourceCombobox } from "./agents";
import { Details, ScheduleGrid, BindingForm, WorkForm } from "./details";
import { AgentIcon, AppleDecisionSurface, AppleBento2x2, Finished, type CardProps } from "./projects";
import { Triage } from "./triage";
import {
  api,
  clock,
  exactDate,
  errorText,
  viewName,
  agentList,
  origins,
  platforms,
  compactNames,
  classifyProjectBucket,
  reviewsOf,
  countMine,
  needsMe,
  type WorkRow,
  type ReviewItem,
  type WorkDetail,
  type Filters,
  type SourceHealth,
  sourceCount,
  type ChatTarget,
  type WorkList,
  type Access,
  type WorkSource,
  type RecordLine,
  type Entry,
  type Platform,
  type Bucket,
} from "./model";
type Panel =
  | { kind: "agents" }
  | { kind: "health" }
  | { kind: "edit" }
  | { kind: "bind"; source: WorkSource }
  | { kind: "review"; item: ReviewItem }
  | { kind: "assign"; item: ReviewItem }
  | { kind: "memory"; text: string; warning: string | null }
  | { kind: "document"; title: string; text: string }
  | { kind: "record"; records: RecordLine[] };
const defaultFilters: Filters = { view: "all", platforms: [], owner: "", tag: "" };

interface ModalProps {
  title: string;
  onClose: () => void;
  children: ReactNode;
}

function Modal({ title, onClose, children }: ModalProps) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    dialog.current?.showModal();
  }, []);
  function dismiss() {
    dialog.current?.close();
    onClose();
  }
  return (
    <dialog
      ref={dialog}
      onCancel={(event) => {
        event.preventDefault();
        dismiss();
      }}
      aria-label={title}
    >
      <header>
        <h2>{title}</h2>
        <button type="button" className="icon-button" aria-label="关闭弹窗" onClick={dismiss}>
          <X size={18} />
        </button>
      </header>
      <div className="modal-body">{children}</div>
    </dialog>
  );
}

type Selection = { row: string; review?: string; branch?: string };
type Pop = "source" | "filters" | "context" | null;
type Revert = { item: ReviewItem; token: string; label: string; row: string };
const blank: WorkList = { rows: [], total: 0, next: null, owners: [], tags: [], counts: {} };
async function collect(query: string, filters: Filters, limit?: number) {
  const page = await api.projects(query, filters, 0, Math.min(limit ?? 2000, 2000));
  if (limit === 0) page.rows = [];
  while (page.next != null && page.rows.length < (limit ?? page.total)) {
    const next = await api.projects(
      query,
      filters,
      page.next,
      Math.min(2000, (limit ?? page.total) - page.rows.length),
    );
    page.rows.push(...next.rows);
    page.next = next.next;
  }
  return page;
}
function Meter({
  rows,
  bucket,
  change,
}: {
  rows: WorkRow[];
  bucket: Bucket | null;
  change: (b: Bucket | null) => void;
}) {
  const items = rows.reduce((n, r) => n + countMine(r), 0);
  const parts = (["pending", "uncertain", "steady"] as const).map((id, k) => ({
    id,
    count: rows.filter((r) => classifyProjectBucket(r) === id).length,
    label: ["待拍板", "存疑", "平稳"][k],
    color: ["var(--sw-orange)", "#ff744b", "#00c785"][k],
  }));
  let start = 0;
  return (
    <div className="line meter" data-counts={parts.map((p) => p.count).join("+")}>
      <button type="button" aria-label="显示全部项目" onClick={() => change(null)}>
        <svg width="36" height="36" viewBox="0 0 36 36">
          <title>
            {rows.length} 个项目，{items} 件待办
          </title>
          <circle cx="18" cy="18" r="14" fill="none" stroke="var(--sw-sep-window)" strokeWidth="3.5" />
          {parts.map((part) => {
            const n = (part.count * 100) / (rows.length || 1);
            const offset = start;
            start += n;
            return (
              <circle
                key={part.id}
                cx="18"
                cy="18"
                r="14"
                fill="none"
                stroke={part.color}
                strokeWidth="3.6"
                pathLength="100"
                strokeDasharray={`${String(n)} ${String(100 - n)}`}
                strokeDashoffset={-offset}
                transform="rotate(-90 18 18)"
              />
            );
          })}
          <text x="18" y="22" textAnchor="middle" fill="currentColor" fontSize={items > 99 ? 9 : 12} fontWeight="600">
            {items}
          </text>
        </svg>
      </button>
      {parts.map((part, k) => (
        <button
          type="button"
          key={part.id}
          aria-pressed={bucket === part.id}
          className={bucket === part.id ? "active" : ""}
          onClick={() => change(bucket === part.id ? null : part.id)}
        >
          {k > 0 && <i className="dot" style={{ color: part.color }} />}
          <b>{part.count}</b>
          {part.label}
          {!k && ` (${items}件)`}
        </button>
      ))}
    </div>
  );
}
export function Workbench() {
  const [light, setLight] = useState(() => localStorage.getItem("wm-theme") !== "dark");
  useLayoutEffect(() => {
    document.documentElement.dataset.theme = light ? "light" : "dark";
    localStorage.setItem("wm-theme", light ? "light" : "dark");
  }, [light]);
  const [wide, setWide] = useState(window.innerWidth >= 1480);
  const [nav, setNav] = useState(false);
  const [filters, setFilters] = useState({ ...defaultFilters, view: "recent" });
  const [query, setQuery] = useState("");
  const [bucket, setBucket] = useState<Bucket | null>(null);
  const [limit, setLimit] = useState(40);
  const [layout, setLayout] = useState(loadLayout);
  const [home, setHome] = useState<WorkList>(blank);
  const [data, setData] = useState<WorkList | null>(null);
  const [health, setHealth] = useState<SourceHealth[]>([]);
  const [access, setAccess] = useState<Access | null>(null);
  const [failure, setFailure] = useState("");
  const [listProblem, setListProblem] = useState("");
  const [revision, setRevision] = useState(0);
  const invalidate = useCallback(() => setRevision((n) => n + 1), []);
  const [refreshing, setRefreshing] = useState(false);
  const [selection, select] = useState<Selection | null>(null);
  const [detail, setDetail] = useState<WorkDetail | null>(null);
  const [problem, setProblem] = useState("");
  const [busy, setBusy] = useState<string | null>(null);
  const [notice, setNotice] = useState("");
  const [undo, setUndo] = useState<Revert | null>(null);
  const [panel, setPanel] = useState<Panel | null>(null);
  const [pop, setPop] = useState<Pop>(null);
  const [next, setNext] = useState("");
  const [menu, setMenu] = useState<{ row: WorkRow; x: number; y: number } | null>(null);
  const popAnchor = useRef<HTMLElement | null>(null);
  const origin = useRef<HTMLElement | null>(null);
  const search = useRef<HTMLInputElement>(null);
  const epoch = useRef(0);
  const focusAfter = useRef("");
  const canvas = useRef<HTMLDivElement>(null);
  const view = filters.view;
  const main = view === "all";
  const stream = view === "recent" || view === "workflows";
  const pageLimit = pageLimitForView(view, layout, limit);
  const managing = view === "agents";
  const pool = view === "unsorted";
  const sources = origins(health, access);
  const problems = sources.filter((s) => s.off);
  const offline = problems[0];
  const incomplete =
    !!failure || !!listProblem || !health.length || !!offline || health.some((s) => !s.enabled || !s.lastSuccess);
  const visible = data ?? blank;
  const rows = main && bucket ? visible.rows.filter((row) => classifyProjectBucket(row) === bucket) : visible.rows;
  const waiting = rows
    .filter((row) => countMine(row) > 0)
    .toSorted(
      (a, b) => countMine(b) - countMine(a) || Number(!!b.reviewItems?.length) - Number(!!a.reviewItems?.length),
    );
  const rest = rows.filter((row) => !countMine(row));
  const finished = rest.filter(
    (row) =>
      reviewsOf(row).length > 1 && reviewsOf(row).every((i) => i.result === "returned" || i.result === "approved"),
  );
  const other = rest
    .filter((r) => !finished.includes(r))
    .toSorted(
      (a, b) => Number(classifyProjectBucket(b) === "uncertain") - Number(classifyProjectBucket(a) === "uncertain"),
    );
  const current =
    rows.find((row) => row.id === selection?.row) ??
    (wide && !managing && !stream ? (waiting[0] ?? other[0] ?? rows[0]) : undefined);
  const curItems = current ? reviewsOf(current) : [];
  const item = curItems.find((i) => i.id === selection?.review) ?? curItems.find(needsMe) ?? curItems[0];
  const branchId =
    current?.branchId ??
    current?.branches?.find((b) => b.id === selection?.branch)?.id ??
    current?.branches?.find(
      (b) => b.id === item?.id || b.id === (item?.id === "inventory" ? "workbench/intake" : "workbench/home-design"),
    )?.id ??
    current?.branches?.[0]?.id;
  const number = home.rows.filter((r) => countMine(r) > 0).length;
  const things = home.rows.reduce((n, r) => n + countMine(r), 0);
  const countPool = home.counts.unsorted ?? 0;
  const last = Math.max(0, ...health.map((s) => s.lastSuccess ?? 0));
  useEffect(() => {
    const resize = () => {
      setWide(window.innerWidth >= 1480);
      if (window.innerWidth > 960) setNav(false);
    };
    window.addEventListener("resize", resize);
    return () => window.removeEventListener("resize", resize);
  }, []);
  useEffect(() => {
    let live = true;
    let previous = "";
    let reading = false;
    async function poll() {
      if (reading) return;
      reading = true;
      try {
        const [h, a] = await Promise.all([api.health(), agentList()]);
        if (!live) return;
        const val = JSON.stringify([h, a]);
        setFailure("");
        if (previous !== val) {
          previous = val;
          setHealth(h);
          setAccess(a);
          invalidate();
        }
      } catch (e) {
        if (live) setFailure(errorText(e));
      } finally {
        reading = false;
      }
    }
    void poll();
    const timer = setInterval(() => void poll(), 1800);
    return () => {
      live = false;
      clearInterval(timer);
    };
  }, [invalidate]);
  useEffect(() => {
    let active = true;
    const delay = window.setTimeout(
      () => {
        const global = collect("", defaultFilters);
        const same = main && !query && !filters.category && !filters.owner && !filters.tag && !filters.platforms.length;
        void Promise.all([global, same || managing ? global : collect(query, filters, pageLimit)]).then(
          ([base, page]) => {
            if (!active) return;
            setHome(base);
            setData(page);
            setListProblem("");
          },
          (e) => {
            if (active) setListProblem(errorText(e));
          },
        );
      },
      query ? 120 : 0,
    );
    return () => {
      active = false;
      window.clearTimeout(delay);
    };
  }, [filters, main, managing, query, pageLimit, revision]);
  useEffect(() => {
    if (!branchId) {
      setDetail(null);
      return;
    }
    let active = true;
    void api.detail(branchId).then(
      (value) => {
        if (active) {
          setDetail(value);
          setProblem("");
        }
      },
      (e) => {
        if (active) {
          setProblem(errorText(e));
          setDetail(null);
        }
      },
    );
    return () => {
      active = false;
    };
  }, [branchId, revision]);
  useEffect(() => {
    if (notice) {
      const t = setTimeout(() => setNotice(""), 6500);
      return () => clearTimeout(t);
    }
  }, [notice]);
  useEffect(() => {
    if (undo) {
      const t = setTimeout(() => setUndo(null), 8000);
      return () => clearTimeout(t);
    }
  }, [undo]);
  useLayoutEffect(() => {
    if (!data) return;
    if (selection && !data.rows.some((r) => r.id === selection.row)) {
      select(null);
      setPanel(null);
      setNotice("当前项目已移出可见范围");
    }
    if (!focusAfter.current || busy) return;
    const target = document.querySelector<HTMLElement>(`[data-row="${CSS.escape(focusAfter.current)}"]`);
    if (target) {
      focusAfter.current = "";
      (target.querySelector<HTMLElement>("button:not(:disabled)") ?? target).focus({ preventScroll: true });
      target.scrollIntoView({ block: "nearest" });
    }
  }, [data, selection, busy]);
  useEffect(() => {
    if (!pop) return;
    const close = (e: MouseEvent) => {
      if (!(e.target as HTMLElement).closest(".pop,[data-pop]")) setPop(null);
    };
    document.addEventListener("mousedown", close);
    return () => document.removeEventListener("mousedown", close);
  }, [pop]);
  function showPop(type: Pop, anchor: HTMLElement) {
    popAnchor.current = anchor;
    setPop(pop === type ? null : type);
    setNav(false);
  }
  function dismissPop() {
    setPop(null);
    popAnchor.current?.focus();
  }
  function closeDetail() {
    select(null);
    if (!wide) setDetail(null);
    requestAnimationFrame(() => origin.current?.focus({ preventScroll: true }));
  }
  function reset(nextFilters: Filters) {
    epoch.current++;
    setFilters(nextFilters);
    setData(null);
    select(null);
    setDetail(null);
    setNext("");
    setLimit(40);
    setUndo(null);
    setNav(false);
    setPop(null);
    setNotice("");
    canvas.current?.scrollTo(0, 0);
  }
  function go(id: string) {
    setQuery("");
    setBucket(id === "action" ? "pending" : null);
    reset({ ...defaultFilters, view: id === "action" ? "all" : id });
  }
  function toggleSource(id: string) {
    const old = filters.platforms;
    setBucket(null);
    reset({
      ...filters,
      view: managing ? "all" : view,
      platforms: !id ? [] : old.includes(id) ? old.filter((s) => s !== id) : [...old, id],
    });
  }
  function inspect(row: WorkRow, review?: string, branch?: string) {
    if (!document.activeElement?.closest(".inspector")) origin.current = document.activeElement as HTMLElement;
    setNext("");
    select({ row: row.id, review, branch });
    setPop(null);
    if (!wide) requestAnimationFrame(() => document.querySelector<HTMLElement>(".inspector")?.focus());
  }
  async function refresh(source?: Platform) {
    setRefreshing(true);
    try {
      if (source === "Agent API") {
        go("agents");
        return;
      }
      await Promise.all(
        (source ? [source] : platforms)
          .filter((p) => p !== "Agent API" && health.find((s) => s.platform === p)?.enabled !== false)
          .map((p) => api.refresh(p)),
      );
      setHealth(await api.health());
    } catch (e) {
      setNotice(errorText(e));
    } finally {
      invalidate();
      setRefreshing(false);
    }
  }
  async function run(fn: () => Promise<unknown>) {
    if (busy) return;
    setBusy("write");
    try {
      await fn();
    } catch (e) {
      setNotice(errorText(e));
    } finally {
      setBusy(null);
      invalidate();
    }
  }
  function act(row: WorkRow, i: ReviewItem, op: string, token?: string) {
    void run(async () => {
      if (op === "locate") {
        await api.relocate(`review:${i.id}`);
        return;
      }
      const result = await api.review(i.id, op, i.digest, token);
      if (op === "open") {
        setUndo(null);
        inspect(row, i.id);
        return;
      }
      if (op === "folder") return;
      if (result.warning) setNotice(result.warning);
      const target =
        op === "undo"
          ? i
          : (reviewsOf(row).find((v) => v.id !== i.id && needsMe(v)) ??
            waiting
              .filter((v) => v.id !== row.id)
              .flatMap(reviewsOf)
              .find(needsMe));
      const nextRow = target && rows.find((r) => reviewsOf(r).includes(target));
      setNext(target?.id ?? "");
      focusAfter.current = target?.id ?? row.id;
      select(wide && nextRow ? { row: nextRow.id, review: target?.id } : null);
      setUndo(
        result.token
          ? {
              row: row.id,
              item: i,
              token: result.token,
              label: op === "return" ? "退回" : i.id === "home" ? "采用" : i.platform === "Agent API" ? "确认" : "验收",
            }
          : null,
      );
      if (op === "undo") setNotice("已撤销，恢复原核阅状态");
    });
  }
  async function showRecord(row: WorkRow) {
    if (row.id === "workbench") {
      try {
        const result = await api.record();
        setPanel({ kind: "memory", ...result });
      } catch (e) {
        setNotice(errorText(e));
      }
      return;
    }
    try {
      const current = (await collect("", { ...defaultFilters, view })).rows.find((v) => v.id === row.id);
      if (!current) throw Error("该项目已移出可见范围");
      const text = [
        `# ${current.project}`,
        ...(current.branches ?? [current]).map(
          (b) => `## ${b.title}\n${b.platforms.join("、")} · ${b.progress ?? "暂无进展记录"}`,
        ),
        ...reviewsOf(current).map((i) => `${i.title} ${i.version} · ${i.result}`),
      ].join("\n\n");
      setPanel({ kind: "memory", text, warning: null });
    } catch (e) {
      setNotice(errorText(e));
    }
  }
  async function openChat(target: ChatTarget) {
    if (busy) return;
    setBusy("chat-navigation");
    setNotice("");
    try {
      setNotice(await api.chat(target));
    } catch (error) {
      setNotice(errorText(error));
    } finally {
      setBusy(null);
    }
  }

  async function open(entry: Entry, copy = false) {
    if (busy) return;
    const version = epoch.current;
    setBusy(entry.id);
    try {
      const result = await api.open(entry.id, copy);
      if (version !== epoch.current) return;
      if (result.kind === "record") setPanel({ kind: "record", records: result.records });
      else if (result.kind === "document") setPanel(result);
      else if (result.kind === "path") {
        await navigator.clipboard.writeText(result.path);
        setNotice("已复制路径");
      } else if (result.kind === "launched") {
        setNotice("已启动目标，请查看 Windows 窗口");
        if (entry.kind === "artifact") invalidate();
      } else {
        setNotice(result.message);
        if (result.kind === "forbidden") {
          setData(null);
          closeDetail();
        }
        invalidate();
      }
    } catch (error) {
      if (version === epoch.current) setNotice(errorText(error));
    } finally {
      setBusy(null);
    }
  }

  function shortcuts(e: KeyboardEvent) {
    if (panel || e.defaultPrevented || !(e.target instanceof HTMLElement)) return;
    const el = e.target;
    if (e.ctrlKey && e.key.toLowerCase() === "k") {
      e.preventDefault();
      setPop(null);
      setNav(false);
      if (!wide) select(null);
      const focusSearch = () => {
        search.current?.focus();
        search.current?.select();
      };
      if (managing) {
        go("all");
        requestAnimationFrame(focusSearch);
      } else focusSearch();
      return;
    }
    if (e.key === "Escape") {
      if (pop) dismissPop();
      else if (nav) setNav(false);
      else if (selection) closeDetail();
      else if (query || filters.platforms.length || filters.tag || filters.category || filters.owner || bucket)
        go(view);
      else setNotice("");
      return;
    }
    if ((e.key === "ArrowDown" || e.key === "ArrowUp") && !el.closest("select,textarea,.inspector")) {
      if (el.matches("input") && !el.closest(".search") && !el.matches("[type=checkbox]")) return;
      const options = Array.from(
        document.querySelectorAll<HTMLElement>(pop ? ".pop-list button:not(:disabled)" : "[data-row]"),
      );
      if (!options.length) return;
      e.preventDefault();
      const at = options.indexOf(el.closest<HTMLElement>(pop ? "button" : "[data-row]") ?? el);
      options[Math.max(0, Math.min(options.length - 1, at + (e.key === "ArrowDown" ? 1 : -1)))].focus();
    }
  }
  useEffect(() => {
    document.addEventListener("keydown", shortcuts);
    return () => document.removeEventListener("keydown", shortcuts);
  });
  function props(row: WorkRow): CardProps {
    return {
      row,
      sources,
      active: selection?.row === row.id,
      selected: selection?.review,
      next,
      inspect: (review, branch) => inspect(row, review, branch),
      act: (i, op) => act(row, i, op),
      openEntry: (entry) => void open(entry),
      retry: (p) => void refresh(p),
      busy: !!busy || refreshing,
    };
  }
  const settings = () => {
    setPop(null);
    setPanel({ kind: "health" });
  };
  const updateAgents = (a: Access, removed?: string) => {
    setAccess(a);
    if (removed) {
      setHome(blank);
      setData(null);
      setDetail(null);
      select(null);
      setUndo(null);
      setMenu(null);
      setPanel(null);
      setQuery("");
      epoch.current++;
    }
    invalidate();
  };
  const filterActive = !!(
    query ||
    filters.category ||
    filters.owner ||
    filters.tag ||
    filters.platforms.length ||
    bucket
  );
  return (
    <div className="app">
      {nav && <button type="button" aria-label="收起导航" className="veil navveil" onClick={() => setNav(false)} />}
      <aside className={`sidebar ${nav ? "show" : ""}`}>
        <div className="line brand">
          <span className="brandmark">
            <LayoutGrid size={13} />
          </span>
          <b>我的工作台</b>
          <button type="button" className="theme" aria-label="切换主题" onClick={() => setLight(!light)}>
            {light ? <Moon size={15} /> : <Sun size={15} />}
          </button>
        </div>
        <nav>
          <div className="group-title">工作台</div>
          <button className={view === "recent" ? "nav active" : "nav"} type="button" onClick={() => go("recent")}>
            <Clock3 size={15} />
            最近工作
          </button>
          <button
            type="button"
            className={`nav ${main && bucket !== "pending" ? "active" : ""}`}
            onClick={() => go("all")}
          >
            <Layers size={15} />
            我的项目<span>{home.total}</span>
          </button>
          <button
            type="button"
            className={`nav sub ${bucket === "pending" ? "active" : ""}`}
            onClick={() => go("action")}
          >
            <i className="dot" style={{ color: "var(--sw-orange)" }} />
            等我处理
            <span className="amber">
              {number} · {things}件
            </span>
          </button>
          <button
            type="button"
            className={`nav ${view === "workflows" ? "active" : ""}`}
            onClick={() => go("workflows")}
          >
            <Workflow size={15} />
            工作流索引
          </button>
          <button type="button" className={`nav ${view === "schedule" ? "active" : ""}`} onClick={() => go("schedule")}>
            <Clock3 size={15} />
            定时与后台<span className="amber">{home.counts.unknown ? `${home.counts.unknown} 未知` : ""}</span>
          </button>
          <div className="line between group-title">
            未归属池 <span>不计入项目</span>
          </div>
          <button type="button" className={`nav ${pool ? "active" : ""}`} onClick={() => go("unsorted")}>
            <Inbox size={15} />
            待整理会话<span>{countPool}</span>
          </button>
        </nav>
        <div className="dock">
          <div className="line between">
            <span>
              已接入{" "}
              <b>
                {sources.filter((s) => s.enabled && !s.off && !!(s.last || s.info)).length}/{sources.length}
              </b>{" "}
              {problems.length > 0 && <span className="danger">· {problems.length} 离线</span>}
            </span>
            <button className="blue" type="button" onClick={() => (managing ? settings() : go("agents"))}>
              {managing ? "管理中" : "管理"}
            </button>
          </div>
          <div className="dock-grid">
            {sources.slice(0, 6).map((s) => (
              <button
                type="button"
                key={s.id}
                aria-label={`${s.name + (s.off ? " 离线" : "")} 来源`}
                onClick={() => {
                  if (!s.enabled || s.off) {
                    settings();
                    return;
                  }
                  setQuery("");
                  setBucket(null);
                  reset({ ...defaultFilters, view: "recent", platforms: [s.id] });
                }}
              >
                <AgentIcon
                  platform={s.platform}
                  name={s.name}
                  size={36}
                  dock
                  offline={s.off || !s.enabled || (!s.last && !s.info)}
                />
              </button>
            ))}
            <button
              className="add"
              type="button"
              aria-label="全部来源与本机 Agent"
              data-pop
              onClick={(e) => (sources.length > 6 ? showPop("source", e.currentTarget) : go("agents"))}
            >
              {sources.length > 6 ? `+${sources.length - 6}` : <Plus size={13} />}
            </button>
          </div>
        </div>
      </aside>
      <main className="stage">
        <header className="top line">
          <button className="menu-toggle" type="button" aria-label="展开导航" onClick={() => setNav(true)}>
            <Menu size={16} />
          </button>
          <h1>{managing ? "本机 Agent 接入" : viewName(view)}</h1>
          {main && (
            <Meter
              rows={home.rows}
              bucket={bucket}
              change={(b) => {
                if (filterActive) go("all");
                setBucket(b);
                select(null);
              }}
            />
          )}
          {pool && (
            <span className="hint">
              共 {visible.total} 条 · 已加载 {visible.rows.length} 条{" "}
              <span className="wide-only"> · 原会话保留在原平台</span>
            </span>
          )}
          {managing && <span className="hint">仅本机 127.0.0.1 · 每个助手独立密钥</span>}
          <span className="grow" />
          {!managing && (
            <>
              <div className="search line">
                <Search size={13} />
                <input
                  type="search"
                  ref={search}
                  aria-label="搜索"
                  placeholder={pool ? "搜索未归属会话" : stream ? "搜索工作、步骤或助手" : "搜索项目、版本或原件"}
                  value={query}
                  onChange={(e) => {
                    setQuery(e.target.value);
                    setLimit(40);
                    setBucket(null);
                  }}
                />
                {!query && <kbd>Ctrl K</kbd>}
              </div>
              {!pool && (
                <button
                  type="button"
                  className="filter-button"
                  data-pop
                  aria-expanded={pop === "filters"}
                  onClick={(e) => showPop("filters", e.currentTarget)}
                >
                  {filters.category ? compactNames[filters.category] : "领域"}
                  <ChevronDown size={12} />
                </button>
              )}
            </>
          )}
          <button
            type="button"
            data-pop
            className={filters.platforms.length || pop === "source" ? "blue" : ""}
            aria-expanded={pop === "source"}
            onKeyDown={(e) => {
              if (e.key === "ArrowDown") {
                e.stopPropagation();
                e.preventDefault();
                showPop("source", e.currentTarget);
              }
            }}
            onClick={(e) => showPop("source", e.currentTarget)}
          >
            {managing
              ? `全部来源 (${sources.length})`
              : `来源${filters.platforms.length ? ` ${filters.platforms.length}` : ""}`}
            <ChevronDown size={12} />
          </button>
          {managing ? (
            <button type="button" className="primary" onClick={() => document.getElementById("agent-name")?.focus()}>
              新建接入
            </button>
          ) : (
            !pool && (
              <>
                <button type="button" className={`sync ${offline ? "danger" : ""}`} onClick={settings}>
                  <i
                    className="dot"
                    style={{ color: offline ? "var(--sw-red)" : incomplete ? "var(--sw-orange)" : "var(--sw-green)" }}
                  />
                  <time>{offline ? `${offline.name.slice(0, 14)} 离线` : clock(last)}</time>
                </button>
                <button aria-label="同步来源" type="button" disabled={refreshing} onClick={() => void refresh()}>
                  <RefreshCw size={13} />
                </button>
              </>
            )
          )}
        </header>
        {pop === "source" && (
          <SourceCombobox
            sources={sources}
            access={access}
            selected={filters.platforms}
            toggle={toggleSource}
            close={dismissPop}
            manage={() => (managing ? settings() : go("agents"))}
          />
        )}
        {pop === "filters" && (
          <div className="pop filters">
            <strong>业务领域</strong>
            <div className="pop-list">
              {Object.entries({ "": "全部", ...compactNames }).map(([key, name]) => (
                <button type="button" key={key} onClick={() => reset({ ...filters, category: key })}>
                  {name}
                </button>
              ))}
            </div>
            <select
              aria-label="负责人"
              value={filters.owner}
              onChange={(e) => reset({ ...filters, owner: e.target.value })}
            >
              <option value="">全部负责人</option>
              {visible.owners.map((n) => (
                <option key={n}>{n}</option>
              ))}
            </select>
            <select aria-label="标签" value={filters.tag} onChange={(e) => reset({ ...filters, tag: e.target.value })}>
              <option value="">全部标签</option>
              {visible.tags.map((n) => (
                <option key={n}>{n}</option>
              ))}
            </select>
            <button type="button" onClick={() => go(view)}>
              重置筛选
            </button>
          </div>
        )}
        {offline && !managing && (
          <div className="outage line" role="alert">
            <AgentIcon platform={offline.platform} offline size={22} />
            <span className="grow">
              <b className="danger">{offline.name} 暂时无法读取</b>（上次同步 {clock(offline.last)}）·
              其余可用来源照常处理，可能仍有待办未同步。
            </span>
            <button
              type="button"
              className="primary"
              disabled={refreshing}
              onClick={() => void refresh(offline.platform)}
            >
              重试读取
            </button>
          </div>
        )}
        {(failure || listProblem) && (
          <div role="alert" className="outage">
            数据暂不完整 · {failure || listProblem}{" "}
            <button type="button" onClick={invalidate}>
              重试
            </button>
          </div>
        )}
        {pool ? (
          <Triage
            key={query + filters.platforms.join()}
            rows={visible.rows}
            total={visible.total}
            projects={home.rows}
            refresh={(delta) => {
              setLimit((n) => Math.max(0, n + delta));
              invalidate();
            }}
            more={() => setLimit((n) => n + 40)}
            inspect={(r) => inspect(r)}
          />
        ) : (
          <div
            className="canvas"
            ref={canvas}
            onContextMenu={(e) => {
              const target = (e.target as HTMLElement).closest<HTMLElement>("[data-project]");
              const row = rows.find((r) => r.id === target?.dataset.project);
              if (row) {
                e.preventDefault();
                setMenu({
                  row,
                  x: Math.min(e.clientX, window.innerWidth - 230),
                  y: Math.min(e.clientY, window.innerHeight - 176),
                });
                showPop("context", target ?? e.currentTarget);
              }
            }}
          >
            {managing ? (
              <AgentAccess
                access={access}
                changed={updateAgents}
                settings={settings}
                view={(id) => reset({ ...defaultFilters, platforms: [id] })}
              />
            ) : !data && !stream ? (
              <div className="blank">正在读取本机工作记录…</div>
            ) : stream ? (
              <Recent
                loading={!data}
                failed={!!listProblem}
                layout={layout}
                setLayout={setLayout}
                searching={!!query.trim()}
                onChat={openChat}
                key={view + filters.platforms.join() + query}
                rows={pageLimit != null && rows.length > pageLimit ? rows.slice(0, pageLimit) : rows}
                total={visible.total}
                sources={filters.platforms}
                health={health}
                filter={(source) =>
                  reset({ ...filters, platforms: source && !filters.platforms.includes(source) ? [source] : [] })
                }
                more={() => setLimit((n) => n + 40)}
                inspect={(row) => inspect(row)}
                open={(entry) => void open(entry)}
                busy={!!busy}
                scope={(allow) =>
                  void run(async () => {
                    await api.scope("ClawChat groups", allow);
                    setHealth(await api.health());
                    reset(filters);
                  })
                }
              />
            ) : main ? (
              <>
                {(!bucket || bucket === "pending") && (
                  <section className="section">
                    <div className="section-label line between">
                      <strong>待你拍板</strong>
                      <span>
                        {waiting.length} 个项目 · 共 {waiting.reduce((n, r) => n + countMine(r), 0)} 件
                      </span>
                    </div>
                    <div className="stack">
                      {waiting.map((row) => (
                        <AppleDecisionSurface key={row.id} {...props(row)} />
                      ))}
                    </div>
                    {!waiting.length && (
                      <p className="blank">
                        {incomplete
                          ? "可见范围内暂无待办，来源不完整，仍需核对。"
                          : filterActive
                            ? "当前筛选范围内暂无待办。"
                            : "当前项目没有等你拍板的事项。"}
                      </p>
                    )}
                  </section>
                )}
                {bucket !== "pending" && (
                  <section className="section">
                    <div className="section-label line between">
                      <strong>
                        {bucket === "uncertain" ? "存疑项目" : bucket === "steady" ? "平稳项目" : "其余项目"}
                      </strong>
                      <span>
                        {!bucket &&
                        other.length === 4 &&
                        other.filter((r) => classifyProjectBucket(r) === "uncertain").length === 2
                          ? "上排存疑 · 下排平稳"
                          : `${rest.length} 个项目`}
                      </span>
                    </div>
                    <div className="bento-grid">
                      {other.map((row) => (
                        <AppleBento2x2 key={row.id} {...props(row)} />
                      ))}
                    </div>
                    {finished.map((row) => (
                      <Finished key={row.id} {...props(row)} />
                    ))}
                  </section>
                )}
              </>
            ) : (
              <div className="stack">
                {rows.map((row) => (
                  <button
                    type="button"
                    key={row.id}
                    data-project={row.id}
                    data-row={row.id}
                    className="surface schedule-row"
                    onClick={() => inspect(row)}
                  >
                    <span className="line">
                      <AgentIcon platform={row.platforms[0]} size={24} />
                      <strong className="ellipsis">{row.title}</strong>
                      <small>{row.platforms[0]}</small>
                    </span>
                    {row.schedules.map((s, k) => (
                      <ScheduleGrid key={s.rule + String(k)} s={s} />
                    ))}
                    <span className="ellipsis hint">{row.progress ?? row.recent}</span>
                  </button>
                ))}
              </div>
            )}
            {!managing && filterActive && !stream && (
              <button type="button" className="blue" onClick={() => go(view)}>
                清除搜索和筛选
              </button>
            )}
          </div>
        )}
        {notice && !undo ? (
          <div className="toast line" role="status">
            {notice}
            <button type="button" onClick={() => setNotice("")}>
              <X size={14} />
            </button>
          </div>
        ) : (
          undo && (
            <div className="toast line" role="status">
              {notice && <span>{notice}</span>}已{undo.label}「{undo.item.title} {undo.item.version}」（仅本地记录）
              <button
                type="button"
                disabled={!!busy}
                onClick={() => {
                  const r = home.rows.find((r) => r.id === undo.row);
                  if (r) {
                    setBucket(null);
                    act(r, undo.item, "undo", undo.token);
                  }
                }}
              >
                <Undo2 size={13} />
                撤销{undo.label}
              </button>
            </div>
          )
        )}
      </main>
      {current && !managing && (
        <>
          {!wide && <button className="veil" aria-label="关闭详情" type="button" onClick={closeDetail} />}
          <Details
            key={current.id}
            row={current}
            item={item}
            detail={detail?.id === branchId ? detail : null}
            health={health}
            busy={!!busy}
            problem={problem}
            act={props(current).act}
            onClose={closeDetail}
            onSelect={props(current).inspect}
            onChat={openChat}
            onOpen={open}
            onRelocate={(entry) => void run(() => api.relocate(entry.id))}
            onFileReview={(id, value) => void run(() => api.fileReview(id, value))}
            onAttach={(s) => void run(() => api.attachFile(s.id))}
            onEdit={() => setPanel({ kind: "edit" })}
            onBind={(source) => setPanel({ kind: "bind", source })}
            onExport={() => void showRecord(current)}
          />
        </>
      )}
      {pop === "context" && menu && (
        <div className="pop menu" style={{ top: menu.y, left: menu.x }}>
          <button type="button" onClick={() => inspect(menu.row)}>
            打开项目详情
          </button>
          <button
            type="button"
            onClick={() => {
              dismissPop();
              void showRecord(menu.row);
            }}
          >
            导出项目记录
          </button>
          <button
            type="button"
            onClick={() => {
              dismissPop();
              void run(() =>
                navigator.clipboard.writeText([menu.row.title, ...reviewsOf(menu.row).map((i) => i.version)].join(" ")),
              );
            }}
          >
            复制标题与版本
          </button>
        </div>
      )}
      {panel?.kind === "health" && (
        <Modal title="数据来源与可见范围" onClose={() => setPanel(null)}>
          <button
            type="button"
            onClick={() => {
              setPanel(null);
              go("agents");
            }}
          >
            本机 Agent 接入管理 ›
          </button>
          {health
            .filter((h) => h.platform !== "Agent API")
            .map((h) => (
              <section className="card" key={h.platform}>
                <div className="line">
                  <AgentIcon platform={h.platform} offline={!!h.problem} />
                  <b>{h.platform}</b>
                  {h.enabled ? (h.problem ?? sourceCount(h)) : "已移出可见范围"}
                </div>
                <small>上次同步 · {exactDate(h.lastSuccess)}</small>
                <div className="inline">
                  <button
                    type="button"
                    onClick={() =>
                      void run(async () => {
                        await api.scope(h.platform, !h.enabled);
                        setPanel(null);
                        setHome(blank);
                        setHealth(await api.health());
                        go("all");
                      })
                    }
                  >
                    {h.enabled ? "移出可见范围" : "重新接入"}
                  </button>
                  {h.enabled && (
                    <button type="button" onClick={() => void refresh(h.platform)}>
                      重试读取
                    </button>
                  )}
                  {h.enabled &&
                    h.problem &&
                    [h.platform, ...(h.platform === "Codex" ? ["project"] : [])].map((k) => (
                      <button
                        type="button"
                        key={k}
                        onClick={() =>
                          void run(async () => {
                            if (await api.chooseDirectory(k)) await refresh();
                          })
                        }
                      >
                        选择{k === "project" ? "工作台项目" : k}目录
                      </button>
                    ))}
                </div>
              </section>
            ))}
        </Modal>
      )}
      {panel?.kind === "memory" && (
        <Modal title="项目记录" onClose={() => setPanel(null)}>
          <p>{panel.warning}</p>
          <pre>{panel.text}</pre>
          <button type="button" onClick={() => void run(() => navigator.clipboard.writeText(panel.text))}>
            复制项目记录
          </button>
          <button
            type="button"
            onClick={() => {
              const a = document.createElement("a");
              a.href = URL.createObjectURL(new Blob([panel.text], { type: "text/markdown" }));
              a.download = "项目记录.md";
              a.click();
              setTimeout(() => URL.revokeObjectURL(a.href), 5000);
            }}
          >
            另存为 Markdown
          </button>
        </Modal>
      )}
      {panel?.kind === "document" && (
        <Modal title={panel.title} onClose={() => setPanel(null)}>
          <pre className="project-record">{panel.text}</pre>
        </Modal>
      )}
      {panel?.kind === "record" && (
        <Modal title="原始工作记录" onClose={() => setPanel(null)}>
          {(busy === "chat-navigation" || notice) && (
            <p role="status">{busy === "chat-navigation" ? "正在打开 ClawChat…" : notice}</p>
          )}
          <button type="button" className="primary" disabled={busy !== null} onClick={() => void openChat("group")}>
            去 ClawChat 项目群
          </button>
          {panel.records.map((record) => (
            <article className="card record" key={record.id}>
              <h3>
                {record.name}
              </h3>
              <small>{exactDate(Date.parse(record.ts))}</small>
              <p>
                {record.text}
              </p>
            </article>
          ))}
        </Modal>
      )}
      {panel?.kind === "edit" && detail && (
        <Modal title="修改工作" onClose={() => setPanel(null)}>
          <WorkForm
            detail={detail}
            done={() => {
              setPanel(null);
              invalidate();
              setNotice("已保存工作修改");
            }}
          />
        </Modal>
      )}
      {panel?.kind === "bind" && detail && (
        <Modal title="调整来源归属" onClose={() => setPanel(null)}>
          <BindingForm
            source={panel.source}
            detail={detail}
            done={() => {
              setPanel(null);
              closeDetail();
              invalidate();
              setNotice("已保存来源归属");
            }}
          />
        </Modal>
      )}
    </div>
  );
}
