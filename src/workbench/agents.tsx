import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState, useRef } from "react";
import { Search, Copy } from "lucide-react";
import { errorText, clock, exactDate, shortId, agentList, type Origin, type Access } from "./model";
import { AgentIcon } from "./projects";
export function SourceCombobox({
  sources,
  access,
  selected,
  toggle,
  close,
  manage,
}: {
  sources: Origin[];
  access: Access | null;
  selected: string[];
  toggle: (s: string) => void;
  close: () => void;
  manage: () => void;
}) {
  const [q, setQ] = useState("");
  const [tab, setTab] = useState(0);
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => {
    input.current?.focus();
  }, []);
  const groups = [sources, sources.filter((s) => !s.info), sources.filter((s) => s.info), sources.filter((s) => s.off)];
  return (
    <div className="pop" role="dialog" aria-label="全部数据来源">
      <div className="line between">
        <b>全部数据来源（{sources.length}）</b>
        <button type="button" onClick={close}>
          <kbd>Esc</kbd>
        </button>
      </div>
      <div className="search" style={{ width: "100%", flex: "none" }}>
        <Search size={14} />
        <input ref={input} placeholder="搜索来源名、ID 或状态" value={q} onChange={(e) => setQ(e.target.value)} />
      </div>
      <div className="tabs">
        {["全部", "内置", "API", "离线"].map((label, k) => (
          <button key={label} type="button" className={tab === k ? "active" : ""} onClick={() => setTab(k)}>
            {label} {groups[k].length}
          </button>
        ))}
      </div>
      <div className="pop-list">
        {groups[tab]
          .filter((s) =>
            `${s.name} #${s.id} ${s.off ? "离线" : s.enabled ? "已接入" : "已移除"}`
              .toLowerCase()
              .includes(q.trim().toLowerCase()),
          )
          .map((s) => (
            <button
              key={s.id}
              type="button"
              disabled={!s.enabled}
              aria-pressed={selected.includes(s.id)}
              className={selected.includes(s.id) ? "active" : ""}
              onClick={() => toggle(s.id)}
              title={s.name + (s.info ? ` · ${exactDate(s.info.created)} · ${s.info.projects} 个项目` : "")}
            >
              <AgentIcon platform={s.platform} name={s.name} offline={s.off} size={22} />
              <span className="ellipsis grow">{s.name}</span>
              {s.info && <small className="mono">{shortId(s.id, access?.agents ?? [])} · API</small>}
              <small className={s.off ? "danger" : ""}>
                {s.off ? `离线 ${clock(s.last)}` : !s.enabled ? "已移除" : !s.info ? "内置" : ""}
              </small>
            </button>
          ))}
      </div>
      <div className="line between">
        <button type="button" onClick={() => toggle("")}>
          清除筛选
        </button>
        <button type="button" className="blue" onClick={manage}>
          来源与 Agent 管理 ›
        </button>
      </div>
    </div>
  );
}
export function AgentAccess({
  access,
  changed,
  view,
  settings,
}: {
  access: Access | null;
  changed: (next: Access, revoked?: string) => void;
  view: (id: string) => void;
  settings: () => void;
}) {
  const [name, setName] = useState("");
  const [secret, setSecret] = useState<{ key: string; id: string } | null>(null);
  const [pending, setPending] = useState("");
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState("");
  const [showKey, setShowKey] = useState(false);
  const [custom, setCustom] = useState(false);
  const [num, setNum] = useState("");
  const focus = (id: string) => requestAnimationFrame(() => document.getElementById(id)?.focus());
  const agents = access?.agents ?? [];
  function cancel() {
    setPending("");
    focus(`revoke${pending}`);
  }
  useEffect(() => {
    if (pending) focus("abort-revoke");
  }, [pending]);
  async function change(action: "create" | "revoke" | "port", port?: number) {
    setBusy(true);
    setMsg("");
    try {
      if (action === "create") {
        const key = await invoke<string>("issue_agent_key", { name: name.trim() });
        setShowKey(false);
        setSecret({ id: "", key });
        const next = await agentList();
        setSecret({ id: next.agents[0].id, key });
        setName("");
        changed(next);
        focus("copy-key");
      } else if (action === "revoke") {
        const k = agents.findIndex((a) => a.id === pending);
        await invoke("revoke_agent_key", { id: pending });
        const next = await agentList();
        changed(next, pending);
        setPending("");
        setMsg("接入已撤销，已清理本机上报记录。");
        focus(next.agents.length ? `revoke${next.agents[Math.min(k, next.agents.length - 1)].id}` : "agent-name");
      } else {
        if (port !== 0 && (!port || port < 1024 || port > 65535 || !Number.isInteger(port)))
          throw Error("请输入 1024 至 65535 的端口号。");
        changed(await invoke<Access>("change_api_port", { port }));
        setCustom(false);
        setMsg("已切换端口，请同步更新助手的接入地址。");
      }
    } catch (e) {
      setMsg(errorText(e));
      void agentList()
        .then((a) => changed(a))
        .catch(() => {});
    } finally {
      setBusy(false);
    }
  }
  return (
    <section
      className="access"
      aria-label="本机 Agent 管理"
      onKeyDown={(e) => {
        if (e.key === "Escape") {
          if (pending) {
            e.stopPropagation();
            cancel();
          } else if (custom) {
            e.stopPropagation();
            setCustom(false);
            focus("custom");
          } else if (secret) {
            e.stopPropagation();
            setSecret(null);
            focus("agent-name");
          }
        }
      }}
    >
      {access?.problem && (
        <div className="danger-block inline">
          <b className="danger">
            {access.problem === "PORT_IN_USE" ? "端口占用" : "监听中断"} · 127.0.0.1:{access.port}
          </b>
          <span className="grow">不影响已有项目与本地验收</span>
          <button type="button" className="primary" disabled={busy} onClick={() => void change("port", 0)}>
            切至可用端口
          </button>
          <button type="button" id="custom" className="pale" onClick={() => setCustom(!custom)}>
            自定义端口
          </button>
          {custom && (
            <form
              className="line"
              onSubmit={(e) => {
                e.preventDefault();
                void change("port", Number(num) || -1);
              }}
            >
              <input
                aria-label="自定义端口号"
                type="number"
                min={1024}
                max={65535}
                required
                value={num}
                onChange={(e) => setNum(e.target.value)}
              />
              <button type="submit" disabled={busy}>
                使用此端口
              </button>
            </form>
          )}
        </div>
      )}
      {msg && <p role="status">{msg}</p>}
      {agents.map((a) => (
        <div key={a.id} className="access-card">
          <div className="line">
            <AgentIcon platform="Agent API" />
            <div className="grow">
              <h3 title={a.name} className="ellipsis">
                {a.name} <small className="mono">{shortId(a.id, agents)}</small>
              </h3>
              <small>
                {a.last ? `最近上报 ${exactDate(a.last)}` : "暂无上报"} · {a.projects} 个项目 · {a.count} 条工作流
              </small>
            </div>
            <span className={access?.problem ? "danger" : "good"}>{access?.problem ? "服务离线" : "已接入"}</span>
          </div>
          {secret?.id === a.id && (
            <>
              <div className="line">
                <input
                  className="grow"
                  readOnly
                  type={showKey ? "text" : "password"}
                  aria-label="一次性密钥"
                  autoComplete="off"
                  value={secret.key}
                  onFocus={(e) => e.currentTarget.select()}
                />
                <button type="button" className="blue" onClick={() => setShowKey(!showKey)}>
                  {showKey ? "隐藏" : "显示"}
                </button>
                <button
                  type="button"
                  className="blue"
                  id="copy-key"
                  onClick={() =>
                    void navigator.clipboard.writeText(secret.key).then(
                      () => setMsg("密钥已复制，请妥善保存。"),
                      () => setMsg("请选中密钥并按 Ctrl+C 复制。"),
                    )
                  }
                >
                  <Copy size={13} />
                  复制一次性密钥
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setSecret(null);
                    setMsg("");
                    focus("agent-name");
                  }}
                >
                  已保存
                </button>
              </div>
              <span className="amber">密钥仅创建时显示一次。助手自报完成不等于 我 已验收。</span>
            </>
          )}
          <div className="line">
            <button type="button" className="blue" onClick={() => view(a.id)}>
              上报记录
            </button>
            <span className="grow" />
            <button
              type="button"
              id={`revoke${a.id}`}
              className="danger"
              disabled={busy || !!secret}
              onClick={() => setPending(a.id)}
            >
              撤销接入
            </button>
          </div>
          {pending === a.id && (
            <div className="danger-block" role="alert">
              <strong className="danger">
                确认撤销「{a.name} {shortId(a.id, agents)}」的本机接入？
              </strong>
              <p>
                密钥会立即失效，工作台将从列表、详情、搜索和后续导出中移除这 {a.count}{" "}
                条上报记录。原平台、原文件和已导出的文件不受影响。
              </p>
              <div className="line">
                <span className="grow" />
                <button type="button" id="abort-revoke" onClick={cancel} disabled={busy}>
                  取消
                </button>
                <button className="destructive" type="button" disabled={busy} onClick={() => void change("revoke")}>
                  确认撤销并清理
                </button>
              </div>
            </div>
          )}
        </div>
      ))}
      <form
        className="access-card"
        onSubmit={(e) => {
          e.preventDefault();
          void change("create");
        }}
      >
        <h3>接入新的本机 Agent</h3>
        <small>
          {agents.length ? "" : "尚未接入外部助手。"}每个助手使用独立密钥，只能读写自身工作流。同一助手按项目编号归组。
        </small>
        <div className="line">
          <input
            id="agent-name"
            className="grow"
            placeholder="输入助手名称，例如印前检查"
            aria-label="助手名称"
            maxLength={48}
            value={name}
            onChange={(e) => setName(e.target.value)}
          />
          <button
            type="submit"
            className="primary"
            disabled={!access || busy || !!secret || !name.trim() || !!access.problem}
          >
            生成密钥
          </button>
        </div>
        <code>
          {access?.address ? "正在监听" : "未监听"} · {access?.endpoint}/{"{id}"}
        </code>
      </form>
      <button className="blue" type="button" onClick={settings}>
        管理内置来源与可见范围 ›
      </button>
    </section>
  );
}
