import codex from "../assets/agents/codex.svg?url";
import workbuddy from "../assets/agents/workbuddy.svg?url";
import antigravity from "../assets/agents/antigravity.svg?url";
import deepseek from "../assets/agents/deepseek.svg?url";
import openclaw from "../assets/agents/openclaw.svg?url";
import { invoke } from "@tauri-apps/api/core";

import config from "../../src-tauri/tauri.conf.json";
export const release = `v${config.version}`;
export const needsMe = (item: ReviewItem) =>
  item.owner === "我" && item.result !== "approved" && item.result !== "returned";
export const countLabel = (view: string, n: number) =>
  n +
  " " +
  (view === "schedule" ? "条任务" : view === "unsorted" ? "条会话" : view === "workflows" ? "条工作流" : "个项目");
export const platforms = ["Codex", "ClawChat", "Antigravity", "WorkBuddy", "DeepSeek Harness", "Agent API"] as const;
export type Platform = (typeof platforms)[number];

const views = [
  ["recent", "最近工作"],
  ["all", "我的项目"],
  ["action", "等我处理"],
  ["schedule", "定时与后台"],
  ["unsorted", "待整理会话"],
  ["workflows", "工作流索引"],
] as const;

const categories = [
  ["operations", "经营分析与周月报"],
  ["planning", "商业策划与经营服务"],
  ["content", "短视频、口播与摄影"],
  ["space", "空间设计与 CAD"],
  ["market", "选址、直播与市场情报"],
  ["web", "网站、看板与软件"],
  ["system", "工作流与工具维护"],
] as const;

export const categoryOptions = [...categories, ["review", "待归类"]] as const;
const categoryName = (id: string) => categoryOptions.find(([key]) => key === id)?.[1] ?? id;
export const viewName = (id: string) => views.find(([key]) => key === id)?.[1] ?? categoryName(id);

export interface Filters {
  view: string;
  platforms: string[];
  owner: string;
  tag: string;
  category?: string;
}

export interface Entry {
  id: string;
  label: string;
  kind: "record" | "folder" | "design" | "source" | "client" | "artifact" | "pipeline";
  available: boolean;
  path: string | null;
  verified: boolean;
}

interface Action {
  entryId?: string | null;
  opened?: boolean;
  title: string;
  owner: string;
  waiting: string | null;
  evidence: string;
}

export interface Schedule {
  delivered?: number | null;
  prompt?: string | null;
  target?: string | null;
  last?: number | null;
  rule: string;
  status: string;
  next: number | null;
  timezone: string | null;
  execution: string | null;
}

export interface Reading {
  key: string;
  version: string;
  unread: boolean | null;
  running: boolean;
  artwork?: string | null;
}

export interface WorkRow {
  reading?: Reading;
  activity?: { preview: Entry; jump: Entry | null; file: Entry | null };
  activeStep?: string;
  activityType?: string;
  branchId?: string;
  excerpt?: string;

  feedback?: ReviewItem[];
  agentIds?: string[];
  turnCount?: number | null;
  stepDone?: number;
  stepTotal?: number;
  stepAgent?: Platform;
  stepActive?: boolean;
  id: string;
  project: string;
  title: string;
  category: string;
  updated: number | null;
  platforms: Platform[];
  progress: string | null;
  progressTime: number | null;
  evidence: string | null;
  reason: string;
  directory?: Entry | null;
  quick: Entry | null;
  actions: Action[];
  schedules: Schedule[];
  edited: boolean;
  recent?: string | null;
  ownerNames?: string[];
  reviewItems?: ReviewItem[];
  branches?: WorkRow[];
  sources?: Pick<WorkSource, "id" | "platform" | "title" | "owner" | "updated">[];
  handoffs?: Handoff[];
}

export interface ReviewItem {
  id: string;
  agent?: string;
  note?: string;
  path?: string | null;
  modified?: number | null;
  rejected?: string | null;
  title: string;
  version: string;
  action: string;
  platform: Platform;
  owner: string;
  result: "pending" | "approved" | "returned" | "changed" | "unavailable";
  available: boolean;
  opened: boolean;
  digest: string | null;
}

export interface Handoff {
  postedAt?: number;
  acceptanceId?: string;
  requestId: string;
  stage: string;
  recipient: string;
  state: string;
  version: string;
  sha256: string;
  marker: string;
  messageId?: string | null;
  file?: string;
  path?: string;
  draft?: string;
  shouldSend?: boolean;
}

export interface WorkSource {
  delivered?: number | null;
  turns?: number;
  steps?: { title: string; status: string }[];
  action?: Action | null;
  id: string;
  bound: boolean;
  owner?: string | null;
  updated?: number | null;
  platform: Platform;
  title: string;
  tags: string[];
  evidence: string | null;
  progress: string | null;
  progressTime: number | null;
  entries: Entry[];
  schedule: Schedule | null;
}

export interface WorkDetail extends WorkRow {
  aliases: string;
  siblings: Pick<WorkRow, "id" | "title" | "quick">[];
  sources: WorkSource[];
}

export interface WorkList {
  rows: WorkRow[];
  total: number;
  next: number | null;
  owners: string[];
  tags: string[];
  counts: Record<string, number>;
}

export function sourceCount(h: SourceHealth) {
  if (h.platform === "Antigravity" && h.childCount != null) return `${h.count} 个主会话 · ${h.childCount} 个子会话`;
  return `${h.count} 条记录`;
}

export interface SourceHealth {
  childCount?: number | null;
  groupScope?: boolean;
  platform: Platform;
  enabled: boolean;
  lastSuccess: number | null;
  problem: string | null;
  count: number;
  refreshing: boolean;
  fileStamp?: [size: number, modified: number] | null;
}

export interface RecordLine {
  id: string;
  ts: string;
  name: string;
  text: string;
}

interface ConversationInfo {
  id: string;
  updated: number | null;
  status: string;
}
export interface ConversationPreview extends ConversationInfo {
  children: (ConversationInfo & { title: string; preview: string | null; folder: Entry | null })[];
}

export type OpenResult =
  | { kind: "document"; title: string; text: string; conversation?: ConversationPreview }
  | { kind: "record"; records: RecordLine[] }
  | { kind: "launched"; platform: Platform }
  | { kind: "path"; path: string }
  | { kind: "missing" | "forbidden" | "unavailable" | "navigation"; message: string };

export type ChatTarget = "group";
export type OpenChat = (target: ChatTarget) => void;

export const api = {
  chat: (target: ChatTarget) => invoke<string>("open_project_chat", { target }),
  chooseDirectory: (kind: string) => invoke<boolean>("choose_source_directory", { kind }),
  list: (query: string, filters: Filters, cursor = 0) => invoke<WorkList>("list_work", { query, filters, cursor }),
  projects: (query: string, filters: Filters, cursor = 0, limit = 100) =>
    invoke<WorkList>("list_projects", { query, filters, cursor, limit }),
  fileThreads: (ids: string[], target: string, undo = false) => invoke<void>("file_threads", { ids, target, undo }),
  review: (id: string, operation: string, digest: string | null, token?: string) =>
    invoke<{ warning: string | null; token?: string }>("review_project_item", { id, operation, digest, token }),
  record: () => invoke<{ text: string; warning: string | null }>("project_record"),
  detail: (id: string) => invoke<WorkDetail>("get_work", { id }),
  open: (entryId: string, copy = false) => invoke<OpenResult>("open_entry", { entryId, copy }),
  health: () => invoke<SourceHealth[]>("source_health"),
  refresh: (sourceId: Platform) => invoke<void>("refresh_source", { sourceId }),
  scope: (sourceId: Platform | "ClawChat groups", allow: boolean) =>
    invoke<void>("set_source_scope", { sourceId, allow }),
  edit: (id: string, fields: Pick<WorkDetail, "project" | "title" | "category" | "aliases">) =>
    invoke<void>("set_work", { id, ...fields }),
  bind: (sourceRef: string, workId: string) => invoke<void>("set_binding", { sourceRef, workId }),
  addBranch: (sourceRef: string, title: string, category: string) =>
    invoke<void>("new_branch", { sourceRef, title, category }),
  unlink: (linkId: string) => invoke<void>("remove_binding", { linkId }),
  fileReview: (entryId: string, complete: boolean) => invoke<void>("file_review", { entryId, complete }),
  attachFile: (sourceId: string) => invoke<boolean>("attach_work_file", { sourceId }),
  relocate: (entryId: string) => invoke<void>("relocate_entry", { entryId }),
};

const dateFormat = new Intl.DateTimeFormat("zh-CN", {
  year: "numeric",
  month: "2-digit",
  day: "2-digit",
  hour: "2-digit",
  minute: "2-digit",
  hour12: false,
});

export const exactDate = (value: number | null | undefined) => (value == null ? "时间待核" : dateFormat.format(value));

export const errorText = (error: unknown) => (error instanceof Error ? error.message : String(error));

export function scheduleTime(s: Schedule) {
  if (["已暂停", "已结束", "已取消"].includes(s.status)) return s.status;
  return s.next ? `${s.status} · 下次 ${exactDate(s.next)}` : `${s.status}，下次时间未知`;
}

export function frequency(rule: string) {
  const fields: Record<string, string> = Object.fromEntries(rule.split(";").map((pair) => pair.split("=")));
  const day: Record<string, string> = { MO: "一", TU: "二", WE: "三", TH: "四", FR: "五", SA: "六", SU: "日" };
  if (!rule) return "排期规则未知";
  if (
    Object.keys(fields).some(
      (key) => !["FREQ", "BYDAY", "BYHOUR", "BYMINUTE", "BYSECOND", "COUNT", "INTERVAL"].includes(key),
    )
  )
    return rule;
  if (
    fields.FREQ === "HOURLY" &&
    !fields.BYHOUR &&
    !fields.BYDAY &&
    !fields.COUNT &&
    !fields.BYMINUTE &&
    !fields.BYSECOND
  )
    return `每 ${fields.INTERVAL || "1"} 小时`;
  if ((fields.INTERVAL && fields.INTERVAL !== "1") || (fields.BYSECOND && fields.BYSECOND !== "0")) return rule;
  if (!/^\d{1,2}$/.test(fields.BYHOUR ?? "") || !/^\d{1,2}$/.test(fields.BYMINUTE ?? "")) return rule;
  const time = `${fields.BYHOUR.padStart(2, "0")}:${fields.BYMINUTE.padStart(2, "0")}`;
  const days = (fields.BYDAY ?? "").split(",");
  const repeat =
    fields.FREQ === "DAILY" && !fields.BYDAY
      ? "每天"
      : fields.FREQ === "WEEKLY" && days.every((d) => day[d])
        ? `每周${days.map((d) => day[d]).join("、")}`
        : null;
  return repeat ? `${repeat} ${time}${fields.COUNT ? `（共 ${fields.COUNT} 次）` : ""}` : rule;
}

export const compactNames: Record<string, string> = {
  web: "软件开发",
  system: "工作流维护",
  operations: "经营分析",
  space: "空间设计",
  content: "视频摄影",
  market: "市场情报",
  planning: "商业策划",
  review: "待归类",
};
const brands: Record<Platform, [string, string]> = {
  Codex: ["codex", codex],
  ClawChat: ["clawchat", openclaw],
  Antigravity: ["antigravity", antigravity],
  WorkBuddy: ["workbuddy", workbuddy],
  "DeepSeek Harness": ["deepseek", deepseek],
  "Agent API": ["api", ""],
};
export function getAgentBrandMeta(source: Platform, offline = false) {
  const [brand, url] = brands[source] ?? brands["Agent API"];
  return { brand, url, offline };
}
export const clock = (date?: number | null) =>
  date ? new Date(date).toLocaleTimeString("zh-CN", { hour: "2-digit", minute: "2-digit", hour12: false }) : "—";
export const reviewsOf = (row: WorkRow) => [...(row.reviewItems ?? []), ...(row.feedback ?? [])];
export const otherActions = (row: WorkRow) =>
  row.actions.filter((a) => !row.feedback?.some((v) => v.title === a.title && v.agent === a.waiting));
export const countMine = (row: WorkRow) => reviewsOf(row).filter(needsMe).length + otherActions(row).length;
export function deriveBentoVisual(row: WorkRow) {
  const schedule = row.schedules.find((s) => !!s.delivered && !s.execution) ?? row.schedules[0];
  const handoff = row.handoffs?.find((h) => h.state === "posted_in_group" && h.messageId) ?? row.handoffs?.[0];
  const accepted = handoff?.state === "accepted" && !!handoff.messageId && !!handoff.acceptanceId;
  const waiting = handoff?.state === "posted_in_group" && !!handoff.messageId;
  const returned = reviewsOf(row).find((i) => i.result === "returned");
  const approved = reviewsOf(row).find((i) => i.result === "approved");
  const kind =
    waiting || accepted
      ? "handoff"
      : schedule
        ? "schedule"
        : returned
          ? "returned"
          : row.stepTotal
            ? "steps"
            : row.turnCount != null
              ? "turns"
              : approved
                ? "approved"
                : "activity";
  const agent: Platform =
    kind === "handoff"
      ? "ClawChat"
      : kind === "steps" && row.stepAgent
        ? row.stepAgent
        : kind === "returned" && returned
          ? returned.platform
          : row.turnCount != null
            ? "DeepSeek Harness"
            : (row.platforms[0] ?? "Agent API");
  return { kind, agent, accepted, waiting, handoff, schedule, returned, approved };
}
export type Bucket = "pending" | "uncertain" | "steady";
export function classifyProjectBucket(row: WorkRow): Bucket {
  if (countMine(row)) return "pending";
  const { waiting, handoff } = deriveBentoVisual(row);
  if (
    waiting ||
    handoff?.state === "awaiting_receipt" ||
    (handoff?.state === "accepted" && (!handoff.acceptanceId || !handoff.messageId)) ||
    row.schedules.some((s) => !s.execution || s.execution.includes("失败")) ||
    row.branches?.some((b) => b.platforms.includes("Agent API") && b.progress?.match(/报告(遇到阻碍|执行失败)/))
  )
    return "uncertain";
  return "steady";
}
export interface AgentInfo {
  id: string;
  name: string;
  last: number | null;
  created: number | null;
  projects: number;
  count: number;
}
export interface Access {
  agents: AgentInfo[];
  address: string | null;
  endpoint: string;
  port: number;
  problem: string | null;
}
export const agentList = () => invoke<Access>("agent_keys");
export type Origin = {
  id: string;
  name: string;
  platform: Platform;
  off: boolean;
  enabled: boolean;
  last: number | null;
  info?: AgentInfo;
};
export const shortId = (id: string, agents: AgentInfo[]) => {
  let size = 4;
  while (size < id.length && agents.some((a) => a.id !== id && a.id.startsWith(id.slice(0, size)))) size++;
  return `#${id.slice(0, size)}`;
};
export function origins(health: SourceHealth[], access: Access | null): Origin[] {
  return [
    ...(["Codex", "ClawChat", "WorkBuddy", "DeepSeek Harness", "Antigravity"] as const).map((platform) => {
      const h = health.find((v) => v.platform === platform);
      return {
        platform,
        id: platform,
        name: platform,
        off: !!h?.problem && h.enabled,
        enabled: h?.enabled ?? true,
        last: h?.lastSuccess ?? null,
      };
    }),
    ...(access?.agents ?? []).map((info) => ({
      id: info.id,
      name: info.name,
      platform: "Agent API" as const,
      off: !!access?.problem,
      enabled: true,
      last: info.last,
      info,
    })),
  ];
}
