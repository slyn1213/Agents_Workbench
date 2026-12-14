import {describe,expect,it} from "vitest";
import {countLabel,classifyProjectBucket,deriveBentoVisual,getAgentBrandMeta,shortId,type AgentInfo,type WorkRow,type Handoff,needsMe,release, type ReviewItem} from "./model";
import config from "../../src-tauri/tauri.conf.json";

describe("workbench",()=>{
 it("keeps handoff and window on the bundle version",()=>expect(config.app.windows[0].title.endsWith(release)).toBe(true));
 it("keeps returned and delegated work out of my queue",()=>{
 const myReview:ReviewItem={id:"home",owner:"我",title:"Homepage",version:"v2",platform:"ClawChat",action:"open",result:"pending",available:true,opened:false,digest:null};
 expect(needsMe(myReview)).toBe(true);
 expect(needsMe({...myReview,result:"returned"})).toBe(false);
 expect(needsMe({...myReview,result:"changed"})).toBe(true);
 expect(needsMe({...myReview,result:"approved"})).toBe(false);
 expect(needsMe({...myReview,owner:"Reviewer"})).toBe(false);
 });
 it("labels the scope of each count",()=>{
 expect(countLabel("action",1)).toBe("1 个项目");
 expect(countLabel("unsorted",12)).toBe("12 条会话");
 expect(countLabel("schedule",3)).toBe("3 条任务");
 });
});

describe("Cupertino project status",()=>{
 const base = {schedules:[], actions:[],platforms:["WorkBuddy"],updated:600000,progress:"整理完成 40%"} as unknown as WorkRow;
 const msg={state:"posted_in_group",messageId:"m",recipient:"A"} as Handoff;
 it("never converts text, time or turns to completed steps",()=>{
 expect(deriveBentoVisual(base).kind).toBe("activity");
 expect(deriveBentoVisual({...base,turnCount:8}).kind).toBe("turns");
 expect(deriveBentoVisual({...base,stepTotal:6,stepDone:4}).kind).toBe("steps");
 });
 it("requires a delivery and a separate acceptance receipt",()=>{
 expect(deriveBentoVisual({...base,handoffs:[{...msg,messageId:null}]}).waiting).toBe(false);
 expect(classifyProjectBucket({...base,handoffs:[msg]})).toBe("uncertain");
 expect(deriveBentoVisual({...base,handoffs:[{...msg,state:"accepted"}]}).accepted).toBe(false);
 expect(deriveBentoVisual({...base,handoffs:[{...msg,state:"accepted",acceptanceId:"a"}]}).accepted).toBe(true);
 });
 it("classifies once and gives a pending decision priority over an unknown execution",()=>{
 const row={...base,schedules:[{delivered:99,execution:null,last:null,next:null,rule:"",status:"已送达"}]};
 expect(classifyProjectBucket(row)).toBe("uncertain");
 const review={owner:"我",result:"pending"} as ReviewItem;
 expect(classifyProjectBucket({...row,reviewItems:[review,review]})).toBe("pending");
 expect(classifyProjectBucket({...base,reviewItems:[{...review,result:"returned"}]})).toBe("steady");
 });
 it("preserves official assets across disconnection and disambiguates short identifiers",()=>{
 const a=getAgentBrandMeta("WorkBuddy");expect(a.url).toBeTruthy();
 expect(getAgentBrandMeta("WorkBuddy",true)).toEqual({...a,offline:true});
 expect(shortId("123456",[{id:"123458"} as AgentInfo])).toBe("#123456");
 });
});
