
import { ChevronRight, Image as ImageIcon, Network, Check } from "lucide-react";
import {
  release,
  errorText,
  clock,
  compactNames,
  deriveBentoVisual,
  needsMe,
  reviewsOf,
  countMine,
  otherActions,
  getAgentBrandMeta,
  type Entry,
  type ReviewItem,
  type Platform,
  type WorkRow,
  type Origin,
  exactDate,
} from "./model";
export function AgentIcon({
  platform,
  size = 30,
  offline = false,
  dock = false,
  name,
}: {
  platform: Platform;
  size?: number;
  offline?: boolean;
  dock?: boolean;
  name?: string;
}) {
  const { brand, url } = getAgentBrandMeta(platform, offline);
  return (
    <span
      className={`icon-wrap ${offline ? "off" : ""}`}
      style={{ width: size, height: size }}
      title={(name ?? platform) + (offline ? " · 离线" : "")}
    >
      <span className={`insignia ${brand}`}>
        {url ? (
          <img alt={platform} src={url} draggable={false} />
        ) : name && size < 26 ? (
          name.slice(0, 1)
        ) : (
          <Network size={size * 0.56} />
        )}
      </span>
      {(dock || offline) && <span className="dotmark" />}
    </span>
  );
}
export interface CardProps {
  row: WorkRow;
  active: boolean;
  selected?: string;
  next?: string;
  sources: Origin[];
  inspect: (id?: string, branch?: string) => void;
  act: (item: ReviewItem, op: string) => void;
  openEntry: (entry: Entry) => void;
  retry: (p: Platform) => void;
  busy: boolean;
}
const reviewLabel = (i: ReviewItem) => (i.id === "home" ? "采用" : i.platform === "Agent API" ? "确认" : "验收");
export function Decisions({
  item,
  act,
  busy,
  primary = true,
  full = false,
}: {
  item: ReviewItem;
  act: CardProps["act"];
  busy: boolean;
  primary?: boolean;
  full?: boolean;
}) {
  const feedback = item.platform === "Agent API";
  if (!item.available)
    return (
      <button className="danger" type="button" disabled={busy} onClick={() => act(item, "locate")}>
        原件丢失 · 重新定位
      </button>
    );
  if (!needsMe(item))
    return (
      <button type="button" disabled={busy} onClick={() => act(item, "open")}>
        复看{feedback ? "反馈" : "原件"}
      </button>
    );
  if (!item.opened)
    return (
      <button type="button" className={primary ? "primary" : "pale"} disabled={busy} onClick={() => act(item, "open")}>
        {feedback ? "查看反馈" : "查看原件"}
      </button>
    );
  const approve = (
    <button type="button" disabled={busy} className={full ? "primary" : "agree"} onClick={() => act(item, "approve")}>
      {reviewLabel(item)}
      {full ? item.title : ""}
    </button>
  );
  return (
    <span className="line actions">
      {!full && approve}
      <button type="button" className="reject" disabled={busy} onClick={() => act(item, "return")}>
        退回{full ? ` ${item.version}` : ""}
      </button>
      {full && approve}
    </span>
  );
}
function anchor(e: React.MouseEvent, open: () => void) {
  if (!(e.target as HTMLElement).closest("button,[data-half]")) open();
}
function rowKey(e: React.KeyboardEvent, open: () => void) {
  if (e.target === e.currentTarget && (e.key === "Enter" || e.key === " ")) {
    e.preventDefault();
    open();
  }
}
function offlineFor(sources: Origin[], platform: Platform, row: WorkRow) {
  return sources.find((s) => s.off && s.platform === platform && (!s.info || row.agentIds?.includes(s.id)));
}
export function AppleDecisionSurface({ row, active, next, selected, sources, inspect, act, busy }: CardProps) {
  const items = reviewsOf(row);
  const mine = items.filter(needsMe);
  const count = countMine(row);
  const compact = items.length === 1 && items[0].platform === "Agent API" && !otherActions(row).length;
  return (
    <article aria-label={row.project} className={`surface decision ${active ? "chosen" : ""}`} data-project={row.id}>
      {!compact && (
        <button type="button" className="decision-title line" data-row={row.id} onClick={() => inspect()}>
          <strong className="ellipsis" title={row.project}>
            {row.project}
          </strong>
          <b className="amber">
            {items.some((i) => i.result === "returned") ? "剩 " : ""}
            {count} 件待拍板
          </b>
          <span className="hint wide-only">
            {compactNames[row.category]} · {clock(row.updated)}
          </span>
          <span className="grow" />
          <span className="blue">
            详情 <ChevronRight size={12} />
          </span>
        </button>
      )}
      {items.length > 0 && (
        <div className="halves">
          {items.map((i) => {
            const ended = i.result === "returned" || i.result === "approved";
            const focus = selected === i.id && active;
            const lit = !ended && (focus || next === i.id);
            const agent = i.platform === "Agent API";
            const open = () => inspect(i.id);
            const stale = offlineFor(sources, i.platform, row);
            const { brand } = getAgentBrandMeta(i.platform);
            return (
              <fieldset
                key={i.id}
                data-row={i.id}
                data-half={i.id}
                tabIndex={-1}
                className={[
                  "half line",
                  brand,
                  lit ? "lit" : "",
                  ended ? "ended" : "",
                  stale ? "stale" : "",
                  compact ? "single" : "",
                ].join(" ")}
                onClick={(e) => {
                  if (!(e.target as HTMLElement).closest("button")) open();
                }}
                onKeyDown={(e) =>
                  rowKey(e, () => {
                    if (!i.opened && needsMe(i)) act(i, i.available ? "open" : "locate");
                    else open();
                  })
                }
              >
                <AgentIcon platform={i.platform} offline={!!stale} name={i.agent} />
                <div className="grow">
                  <div className="line">
                    <strong className="ellipsis" title={compact ? row.project : i.title}>
                      {compact ? row.project : i.title}
                    </strong>
                    <span className="mono">{i.version}</span>
                    {ended ? (
                      <small className={i.result === "returned" ? "danger" : "good"}>
                        {i.result === "returned" ? "已退回" : i.id === "home" ? "已采用" : "已验收"}
                      </small>
                    ) : stale ? (
                      <small className="amber">历史快照</small>
                    ) : i.opened ? (
                      <b className="blue">{focus ? "核对中" : "已核阅"}</b>
                    ) : next === i.id ? (
                      <b className="blue">下一待看</b>
                    ) : i.rejected && i.digest && i.rejected !== i.digest ? (
                      <small className="good">较退回稿有更新</small>
                    ) : (
                      agent && (
                        <small className="ellipsis">
                          {i.agent} · {clock(row.updated)}
                        </small>
                      )
                    )}
                  </div>
                  <div className={`hint ellipsis ${agent ? "danger" : ""}`} title={i.note}>
                    {ended
                      ? i.result === "returned"
                        ? "仅记录本地 · 原件变化后复核"
                        : "已记录本地决定"
                      : agent
                        ? i.note || i.title
                        : `${i.platform} → ${i.owner === "我" ? "我" : i.owner}${i.id === "home" ? " → Codex 落代码" : " → 项目归档"}`}
                  </div>
                </div>
                <Decisions item={i} act={act} busy={busy} primary={mine[0] === i} />
                {compact && <ChevronRight size={14} />}
              </fieldset>
            );
          })}
        </div>
      )}
      {otherActions(row).map((a) => {
        const branch = row.branches?.find((b) =>
          b.actions.some((t) => t.title === a.title && t.evidence === a.evidence),
        );
        return (
          <button
            type="button"
            className="line action-row"
            data-row={a.entryId ?? a.evidence}
            key={a.entryId ?? a.title + a.evidence}
            onClick={() => inspect(undefined, branch?.id)}
          >
            <span className="ellipsis grow">{a.title}</span>
            <span className="blue">查看详情 ›</span>
          </button>
        );
      })}
    </article>
  );
}
function Wave({ turns }: { turns: number }) {
  return (
    <div className="line">
      <span className="wave">
        {Array.from({ length: Math.min(16, turns) }, (_, k) => (
          <i
            key={`wave${String(k)}`}
            style={{
              height: [10, 16, 9, 19, 13, 17, 11, 15][k % 8],
              opacity: 0.38 + (0.62 * (k + 1)) / Math.min(16, turns),
            }}
          />
        ))}
      </span>
      <b>{turns} 轮</b>
    </div>
  );
}
function StepBar({ row }: { row: WorkRow }) {
  const total = row.stepTotal ?? 0;
  const done = row.stepDone ?? 0;
  return (
    <>
      <span className="line ticks" role="img" aria-label={`已完成 ${done} 步，共 ${total} 步`}>
        {total <= 32
          ? Array.from({ length: total }, (_, n) => <i key={`step${String(n)}`} className={n < done ? "filled" : ""} />)
          : "已记录的执行步骤"}
      </span>
      <span className="hint">
        <b className="stepnum">
          {done}/{total}
        </b>{" "}
        步
      </span>
    </>
  );
}
function Flow({ accepted }: { accepted: boolean }) {
  return (
    <svg
      aria-label={accepted ? "已收到接单回执" : "已发出，等待接单"}
      role="img"
      width="150"
      height="22"
      viewBox="0 0 150 22"
      fill="none"
      style={{ color: accepted ? "var(--sw-green-text)" : "#ff6b2b" }}
    >
      <title>{accepted ? "已接单" : "等接单"}</title>
      <circle cx="5" cy="11" r="4" fill="currentColor" />
      <path d="M10 11H130" stroke="currentColor" strokeWidth="1.6" strokeDasharray={accepted ? undefined : "4 3"} />
      <path d="M124 7L131 11L124 15" stroke="currentColor" strokeWidth="1.6" />
      <circle cx="141" cy="11" r="6" stroke="currentColor" strokeWidth="2" fill={accepted ? "currentColor" : "none"} />
    </svg>
  );
}
export function AppleBento2x2({ row, active, inspect, sources, retry, busy, openEntry }: CardProps) {
  const { kind, agent, waiting, accepted, handoff, schedule, returned, approved } = deriveBentoVisual(row);
  const stale =
    offlineFor(sources, agent, row) ??
    sources.find((s) => s.off && row.platforms.includes(s.platform) && (!s.info || row.agentIds?.includes(s.id)));
  const brand = getAgentBrandMeta(agent).brand;
  const open = () => inspect(returned?.id ?? approved?.id);
  const status = stale
    ? `${clock(stale.last)} 快照 · 重试`
    : waiting
      ? "待接单"
      : accepted
        ? "已接单"
        : returned
          ? "已退回"
          : schedule
            ? (schedule.execution ?? "结果未知")
            : row.stepActive
              ? "推进中"
              : approved
                ? "已验收"
                : "详情";
  const note = stale
    ? `${stale.name} 离线，当前显示 ${clock(stale.last)} 快照`
    : waiting
      ? "已发至项目群，尚未收到接单回复"
      : accepted
        ? "对方已确认接手"
        : returned
          ? "仅本地退回，内容更新后再复核"
          : schedule?.delivered
            ? `已送达，${schedule.execution ?? "实际运行结果未知"}`
            : kind === "steps" && row.stepActive
              ? `剩余 ${(row.stepTotal ?? 0) - (row.stepDone ?? 0)} 步由助手继续处理`
              : (row.progress ?? row.recent ?? "查看来源记录");
  return (
    <article
      data-row={row.id}
      tabIndex={-1}
      data-project={row.id}
      aria-label={row.project}
      className={`surface bento ${brand}${stale ? " stale" : ""}${active ? " chosen" : ""}`}
      onKeyDown={(e) => rowKey(e, open)}
      onClick={(e) => anchor(e, open)}
    >
      <div className="line">
        <AgentIcon platform={agent} offline={!!offlineFor(sources, agent, row)} />
        <div className="grow">
          <h3 className="ellipsis" title={row.project}>
            {row.project}
          </h3>
          <div className="hint ellipsis">
            {agent === "Agent API" ? row.ownerNames?.join("、") : agent} · {compactNames[row.category]}
          </div>
        </div>
        <button
          type="button"
          disabled={busy && !!stale}
          className={
            stale || waiting || (schedule && !schedule.execution)
              ? "amber"
              : returned || schedule?.execution?.includes("失败")
                ? "danger"
                : row.stepActive || accepted || approved
                  ? "good"
                  : "blue"
          }
          onClick={() => (stale ? retry(stale.platform) : open())}
        >
          {status}
          <ChevronRight size={13} />
        </button>
      </div>
      <div className="visual line between">
        {kind === "handoff" && handoff ? (
          <>
            <b>{clock(handoff.postedAt)} 已发</b>
            <Flow accepted={!!accepted} />
            <b className="ellipsis" style={{ color: accepted ? "var(--sw-green-text)" : "#ff6b2b" }}>
              {handoff.recipient}
            </b>
          </>
        ) : returned ? (
          <>
            <span className="line">
              <ImageIcon size={16} />
              {returned.title}
            </span>
            <svg width="100" height="22" viewBox="0 0 100 22" stroke="var(--sw-red)" fill="none" strokeWidth="1.5">
              <title>退回</title>
              <path d="M95 15Q50 -4 6 15l8 3" />
            </svg>
            <span className="hint">
              {returned.available
                ? returned.platform === "Agent API"
                  ? "反馈尚未变化"
                  : "原件尚未变化"
                : "原件不可用"}
            </span>
          </>
        ) : row.stepTotal ? (
          <StepBar row={row} />
        ) : schedule || row.turnCount != null ? (
          <>
            {row.turnCount != null ? <Wave turns={row.turnCount} /> : <span>{schedule?.status}</span>}
            {schedule && (
              <span className="line hint">
                {schedule.delivered
                  ? `${clock(schedule.delivered)} 已送达`
                  : schedule.last
                    ? `${clock(schedule.last)} 运行`
                    : "暂无运行记录"}
                {!schedule.execution && <b className="question amber">?</b>}
              </span>
            )}
          </>
        ) : (
          <span className="ellipsis" title={row.progress ?? ""}>
            {approved
              ? `${approved.title} ${approved.version} 已验收`
              : (row.recent ??
                row.branches?.find((b) => b.title !== row.project)?.title ??
                `${row.branches?.flatMap((b) => b.sources ?? []).length ?? 0} 条来源记录`)}
          </span>
        )}
      </div>
      <footer className="line between">
        <span className="ellipsis" title={note}>
          {note}
        </span>
        {!stale && row.directory?.available ? (
          <button className="blue" type="button" onClick={() => row.directory && openEntry(row.directory)}>
            打开目录
          </button>
        ) : (
          <span>
            {stale
              ? "可能已过时"
              : schedule?.next
                ? `下次 ${exactDate(schedule.next)}`
                : waiting || accepted
                  ? "查交接凭据"
                  : `${clock(row.updated)} 更新`}
          </span>
        )}
      </footer>
    </article>
  );
}
export function Finished({ row, inspect }: CardProps) {
  return (
    <button
      type="button"
      data-row={row.id}
      data-project={row.id}
      className="surface finished line"
      onClick={() => inspect()}
    >
      {reviewsOf(row).map((i) => (
        <AgentIcon key={i.id} platform={i.platform} size={24} />
      ))}
      <strong>{row.project}</strong>
      {reviewsOf(row).map((i) => (
        <span key={i.id} className={i.result === "approved" ? "good" : "danger"}>
          {i.result === "approved" && <Check size={12} />} {i.title} {i.version}{" "}
          {i.result === "approved" ? (i.id === "home" ? "已采用" : "已验收") : "已退回（本地）"}
        </span>
      ))}
      <span className="grow" />
      <span className="blue">详情 ›</span>
    </button>
  );
}
