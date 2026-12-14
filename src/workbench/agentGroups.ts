import type { WorkRow } from "./model";
import { layoutKey } from "./reading";

export const agentLayoutKey = "wm-agent-layout";
export type AgentLayout = "details" | "tiles";
export function loadAgentLayout(): AgentLayout {
  return localStorage.getItem(agentLayoutKey) === "tiles" ? "tiles" : "details";
}

export type Layout = "list" | "tiles" | "agent";
export function loadLayout(): Layout {
  const saved = localStorage.getItem(layoutKey);
  return saved === "tiles" || saved === "agent" ? saved : "list";
}

export function pageLimitForView(view: string, layout: Layout, limit: number) {
  if (view === "unsorted") return limit;
  if ((view === "recent" || view === "workflows") && layout !== "agent") return limit;
  return undefined;
}

export function agentGroups(rows: WorkRow[]) {
  const groups = new Map<string, WorkRow[]>();
  // Sorting before partitioning also orders groups by their latest activity.
  const sorted = [...rows].sort(
    (a, b) => (b.updated ?? -Infinity) - (a.updated ?? -Infinity) || a.id.localeCompare(b.id),
  );
  for (const row of sorted) {
    const platform = row.platforms[0];
    const key = platform === "Agent API" ? `api:${row.agentIds?.[0] ?? row.id.split(":")[1] ?? row.id}` : platform;
    const group = groups.get(key);
    if (group) group.push(row);
    else groups.set(key, [row]);
  }
  const ids = [...groups.keys()].filter((key) => key.startsWith("api:")).map((key) => key.slice(4));
  return Array.from(groups, ([key, rows]) => {
    const first = rows[0];
    const platform = first.platforms[0];
    const name = platform === "Agent API" ? first.ownerNames?.[0] || platform : platform;
    let suffix = "";
    if (platform === "Agent API") {
      const id = key.slice(4);
      let n = 4;
      while (n < id.length && ids.some((other) => other !== id && other.startsWith(id.slice(0, n)))) n++;
      suffix = ` #${id.slice(0, n)}`;
    }
    return { key, label: name + suffix, rows };
  });
}
