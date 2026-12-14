import { useState, useEffect, useRef } from "react";
import { Undo2 } from "lucide-react";
import { AgentIcon } from "./projects";
import { api, clock, compactNames, errorText, type WorkRow } from "./model";
export function Triage({
  rows,
  total,
  projects,
  refresh,
  more,
  inspect,
}: {
  rows: WorkRow[];
  total: number;
  projects: WorkRow[];
  refresh: (delta: number) => void;
  more: () => void;
  inspect: (row: WorkRow) => void;
}) {
  const [ids, select] = useState<string[]>([]);
  const [undo, setUndo] = useState<{ ids: string[]; target: string; name: string; before: number } | null>(null);
  const [target, choose] = useState("");
  const [search, setSearch] = useState("");
  const [menu, setMenu] = useState(false);
  const [busy, setBusy] = useState(false);
  const [problem, error] = useState("");
  const last = useRef("");
  const pending = useRef("");
  const root = useRef<HTMLElement>(null);
  const all = useRef<HTMLInputElement>(null);
  const eligible = rows
    .filter(
      (r) =>
        /^(codex|buddy|dsh|ag):thread:/.test(r.id) &&
        r.branches?.length === 1 &&
        r.branches[0].sources?.length === 1 &&
        r.branches[0].sources[0].id === r.id,
    )
    .map((r) => r.id);
  const checked = eligible.filter((id) => ids.includes(id));
  const project = projects.find((r) => r.id === target);
  useEffect(() => {
    if (all.current) all.current.indeterminate = checked.length > 0 && checked.length < eligible.length;
  }, [checked.length, eligible.length]);
  function focus(id: string) {
    const el = root.current?.querySelector<HTMLElement>(`[data-session="${CSS.escape(id)}"]`);
    if (!el) return false;
    el.focus({ preventScroll: true });
    el.scrollIntoView({ block: "nearest" });
    return true;
  }
  useEffect(() => {
    if (pending.current && focus(pending.current)) pending.current = "";
  }, [rows]);
  function cancel() {
    select([]);
    error("");
    setMenu(false);
    if (!focus(last.current)) all.current?.focus();
  }
  function toggle(id: string, shift = false) {
    if (!eligible.includes(id) || busy) return;
    const a = eligible.indexOf(last.current);
    const b = eligible.indexOf(id);
    const range = shift && a >= 0 ? eligible.slice(Math.min(a, b), Math.max(a, b) + 1) : [id];
    select(ids.includes(id) ? ids.filter((k) => !range.includes(k)) : [...new Set([...ids, ...range])]);
    last.current = id;
    error("");
  }
  async function apply(reverse = false) {
    const batch = reverse
      ? undo
      : project && {
          target: project.branches?.[0]?.id ?? project.id,
          name: project.project,
          ids: checked,
          before: total,
        };
    if (!batch || busy) return;
    setBusy(true);
    error("");
    try {
      await api.fileThreads(batch.ids, batch.target, reverse);
      const left = rows.filter((r) => !batch.ids.includes(r.id));
      const start = rows.findIndex((r) => batch.ids.includes(r.id));
      pending.current = reverse ? batch.ids[0] : (left[Math.min(start, left.length - 1)]?.id ?? "");
      last.current = pending.current;
      if (!pending.current)
        requestAnimationFrame(() => root.current?.querySelector<HTMLButtonElement>(".pool-head button")?.focus());
      select(reverse ? batch.ids : []);
      setUndo(reverse ? null : batch);
      refresh((reverse ? 1 : -1) * batch.ids.length);
    } catch (e) {
      requestAnimationFrame(() => {
        if (!focus(reverse ? (rows[0]?.id ?? "") : checked[0])) all.current?.focus();
      });
      error((reverse ? "撤销失败 · " : "归入失败 · ") + errorText(e));
    } finally {
      setBusy(false);
    }
  }
  return (
    <section
      className="triage"
      ref={root}
      aria-label="批量整理"
      onKeyDown={(e) => {
        if (e.key === "Escape" && (menu || checked.length)) {
          e.stopPropagation();
          if (menu) {
            setMenu(false);
            document.getElementById("target-toggle")?.focus();
          } else cancel();
        }
      }}
    >
      <div className="canvas">
        <div className="pool">
          <div className="pool-head line">
            <input
              ref={all}
              aria-label="全选已加载"
              type="checkbox"
              disabled={!eligible.length || busy}
              checked={!!eligible.length && checked.length === eligible.length}
              onChange={(e) => {
                last.current = eligible[0] ?? "";
                select(e.target.checked ? eligible : []);
              }}
            />
            <b>
              {checked.length
                ? `已选 ${checked.length} / ${eligible.length}（全选仅覆盖已加载）`
                : `全选已加载（${eligible.length}）`}
            </b>
            <small>其余 {total - rows.length} 条未加载项不受影响</small>
            <span className="grow" />
            {total > rows.length && (
              <button className="blue" type="button" disabled={busy} onClick={more}>
                加载更多（+40）
              </button>
            )}
          </div>
          {rows.map((row) => {
            const can = eligible.includes(row.id);
            const on = checked.includes(row.id);
            const platform = row.platforms[0];
            return (
              <fieldset
                key={row.id}
                className={`session ${on ? "selected" : ""}`}
                data-row={row.id}
                data-session={row.id}
                tabIndex={-1}
                onClick={(e) => {
                  if (!(e.target as HTMLElement).closest("input,button")) {
                    if (can) toggle(row.id, e.shiftKey);
                    else inspect(row);
                  }
                }}
                onKeyDown={(e) => {
                  if (e.target === e.currentTarget) {
                    if (e.key === " ") {
                      e.preventDefault();
                      toggle(row.id, e.shiftKey);
                    }
                    if (e.key === "Enter") inspect(row);
                  }
                }}
              >
                <input
                  type="checkbox"
                  aria-label={row.title}
                  disabled={!can || busy}
                  checked={on}
                  onChange={(e) => toggle(row.id, (e.nativeEvent as MouseEvent).shiftKey)}
                />
                <span className="line">
                  <AgentIcon platform={platform} size={23} />
                  <span className="agent-name ellipsis">{platform}</span>
                </span>
                <button
                  type="button"
                  className="ellipsis"
                  title={row.title}
                  style={{ display: "block", textAlign: "left" }}
                  onClick={() => inspect(row)}
                >
                  {row.title}
                </button>
                <time>
                  {row.turnCount != null ? `${row.turnCount} 轮 · ` : row.stepTotal ? `${row.stepTotal} 步 · ` : ""}
                  {clock(row.updated)}
                </time>
                <small className="ellipsis">{can ? compactNames[row.category] : "单条调整归属"}</small>
              </fieldset>
            );
          })}
        </div>
      </div>
      {problem && (
        <p className="danger" role="alert">
          {problem}
        </p>
      )}
      {checked.length > 0 ? (
        <div className="batch line">
          <b className="blue">已选 {checked.length} 条</b>
          <small>归入目标项目</small>
          <button
            type="button"
            id="target-toggle"
            className="blue ellipsis"
            style={{ maxWidth: "32%", display: "block" }}
            onClick={() => setMenu(!menu)}
          >
            {project?.project ?? "选择项目"} ▾
          </button>
          {menu && (
            <div className="target-list">
              <input
                aria-label="搜索目标项目"
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                placeholder="搜索目标项目"
              />
              {projects
                .filter((r) => r.project.toLowerCase().includes(search.toLowerCase()))
                .map((r) => (
                  <button
                    key={r.id}
                    type="button"
                    onClick={() => {
                      choose(r.id);
                      setMenu(false);
                      document.getElementById("target-toggle")?.focus();
                    }}
                  >
                    <span className="ellipsis">
                      {r.project} · {compactNames[r.category]}
                    </span>
                  </button>
                ))}
            </div>
          )}
          <span className="grow" />
          <button type="button" disabled={busy} onClick={cancel}>
            取消 (Esc)
          </button>
          <button type="button" className="primary" disabled={busy || !project} onClick={() => void apply()}>
            <span className="ellipsis">
              {problem ? "重试" : "确认归入"}
              {project ? `「${project.project}」` : ""}
            </span>
          </button>
        </div>
      ) : (
        undo && (
          <div className="toast line" role="status">
            已将 {undo.ids.length} 条会话归入「{undo.name}」（{undo.before} → {undo.before - undo.ids.length}
            ），原平台记录不受影响
            <button type="button" disabled={busy} onClick={() => void apply(true)}>
              <Undo2 size={13} />
              撤销本次归入
            </button>
          </div>
        )
      )}
    </section>
  );
}
