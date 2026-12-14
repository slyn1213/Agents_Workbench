// @vitest-environment happy-dom
import {describe,it,expect,afterEach} from "vitest";
import type { WorkRow,Platform } from "./model";
import { agentGroups, pageLimitForView,loadLayout,agentLayoutKey,loadAgentLayout } from "./agentGroups";
import {layoutKey} from "./reading";

function item(id:string,platform:Platform,updated:number|null,agent?:string){
 return {id,platforms:[platform],updated,agentIds:agent?[agent]:[],ownerNames:["同名助手"]} as WorkRow;
}
describe("Agent view",()=>{
 afterEach(()=>{
  localStorage.removeItem(layoutKey);
  localStorage.removeItem(agentLayoutKey);
 });
 it("keeps the Agent presentation independent of the main layout",()=>{
   localStorage.setItem(layoutKey,"agent");
   expect(loadAgentLayout()).toBe("details");
   localStorage.setItem(agentLayoutKey,"tiles");
   expect(loadLayout()).toBe("agent");
   expect(loadAgentLayout()).toBe("tiles");
   localStorage.setItem(layoutKey,"list");
   expect(loadAgentLayout()).toBe("tiles");
   localStorage.setItem(agentLayoutKey,"unknown");
   expect(loadAgentLayout()).toBe("details");
 });
 it("orders groups and rows by activity, preserves input, and keeps undated records last",()=>{
 const rows=[item("a","Codex",null),item("b","ClawChat",15),item("c","Codex",12),item("d","WorkBuddy",null),item("e","Codex",20)];
 const result=agentGroups(rows);
 expect(result.map(g=>g.key)).toEqual(["Codex","ClawChat","WorkBuddy"]);
 expect(result[0].rows.map(r=>r.id)).toEqual(["e","c","a"]);
 expect(rows[0].id).toBe("a");
 expect(agentGroups([])).toEqual([]);
 });
 it("preserves separate same-name API agents and deterministic tie order",()=>{
 const groups=agentGroups([item("z","Agent API",2,"1234aa"),item("a","Agent API",2,"1234aa"),item("b","Agent API",2,"1234ab")]);
 expect(groups.map(g=>g.label)).toEqual(["同名助手 #1234aa","同名助手 #1234ab"]);
 expect(groups[0].rows.map(r=>r.id)).toEqual(["a","z"]);
 });
 it("loads beyond page one without changing triage or the other views",()=>{
 for(const view of ["recent","workflows"]){
 expect(pageLimitForView(view,"agent",40)).toBeUndefined();
 expect(pageLimitForView(view,"tiles",40)).toBe(40);
 expect(pageLimitForView(view,"list",80)).toBe(80);
 }
 expect(pageLimitForView("unsorted","agent",40)).toBe(40);
 expect(pageLimitForView("all","agent",40)).toBeUndefined();
 });
 it("restores layouts and treats unknown values as list",()=>{
 for(const view of ["tiles","agent","list","unknown"]){
 localStorage.setItem(layoutKey,view);
 expect(loadLayout()).toBe(view==="unknown"?"list":view);
 }
 });
});
