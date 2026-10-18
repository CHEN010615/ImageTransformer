import { describe,it,expect } from "vitest";
import { draftOf,parseBytes,ruleOf,initialRule,newer } from "./ui";
describe("规则输入",()=>{
 it("按上下限分别取整并保留不限和零",()=>{expect(parseBytes("",true)).toBeNull();expect(parseBytes("0",false)).toBe(0);expect(parseBytes("0.001",true)).toBe(2);expect(parseBytes("0.001",false)).toBe(1);expect(()=>parseBytes("-1",true)).toThrow();expect(()=>parseBytes("Infinity",false)).toThrow();});
 it("字节规则保存后往返无精度损失",()=>{const rule={...initialRule,minBytes:1,maxBytes:1025};expect(ruleOf(draftOf(rule))).toEqual(rule);});
 it("保留格式顺序并拒绝空格式与倒置范围",()=>{const d=draftOf(initialRule);d.formats=["bmp","jpeg"];expect(ruleOf(d).allowedFormats).toEqual(["bmp","jpeg"]);expect(()=>ruleOf({...d,formats:[]})).toThrow();expect(()=>ruleOf({...d,min:"2",max:"1"})).toThrow();});
 it("拒绝旧任务和旧版本事件",()=>{const j={jobId:"a",revision:4};expect(newer(j,{jobId:"b",revision:5})).toBe(false);expect(newer(j,{jobId:"a",revision:3})).toBe(false);});
});
