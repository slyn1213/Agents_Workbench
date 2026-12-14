// @vitest-environment happy-dom
import {describe,expect,it,afterEach} from "vitest";
import {isUnread,saveMark,loadMarks} from "./reading";
const source={key:"agent-a",version:"v1",running:true,unread:null};
describe("workbench reading state",()=>{
 afterEach(()=>localStorage.removeItem("wm-reading-v1"));
 it("uses platform receipts until a local decision",()=>{
   expect(isUnread({...source,unread:false},{})).toBe(false);
   expect(isUnread(source,{})).toBe(true);
   expect(isUnread({...source,unread:true},saveMark(source,false))).toBe(false);
 });
 it("keeps new versions unread, including a change while the old preview was opening",()=>{
   saveMark(source,false);
   expect(isUnread(source,loadMarks())).toBe(false);
   expect(isUnread({...source,version:"v2"},loadMarks())).toBe(true);
 });
 it("shares explicit unread across views without touching unrelated items",()=>{
   saveMark(source,false);
   const b={...source,key:"agent-b",unread:false};
   saveMark(b,true);
   expect(isUnread(source,loadMarks())).toBe(false);
   expect(isUnread(b,loadMarks())).toBe(true);
 });
});
