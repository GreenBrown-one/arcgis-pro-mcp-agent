import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { ProjectLibrary, type Project } from "../src/components/ProjectLibrary";
import { App } from "../src/App";
const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
const project: Project = {
 schemaVersion:1,id:"a".repeat(32),revision:3,name:"地图项目",category:"规划",tags:"示例",notes:"评价方法",status:"进行中",phase:"待确认迁入",createdAt:"2026-09-21",updatedAt:"2026-09-21",source:"E:/original",managed:"E:/library/files",backup:"F:/backup/files",backupRetained:true,
 assets:[{path:"map.pdf",size:20,sha256:"hash",role:"交付文件",editableSource:null},{path:"map.svg",size:40,sha256:"hash2",role:"可编辑成果",editableSource:null}]
};
let current: Project;
beforeEach(() => {
 current=structuredClone(project);invoke.mockReset();
 invoke.mockImplementation(async (command: string,args?: Record<string,unknown>) => {
  if(command==="library_settings")return {library:"E:/library",backup:"F:/backup"};
  if(command==="library_list")return [structuredClone(current)];
  if(command==="library_confirm_move")return {...current,phase:"已迁入",revision:4};
  if(command==="library_delete_backup")return {...current,backupRetained:false,revision:5};
  if(command==="library_update")return {...current,...(args?.edit as object),revision:4};
  if(command==="library_classify")return {...current,revision:4};
  return null;
 });
});
describe("project custody library",()=>{
 it("starts locally and requests a native inspection only on click",async()=>{
  render(<App/>);await screen.findByRole("heading",{name:"地图项目"});
  expect(invoke.mock.calls.map(c=>c[0])).toEqual(["library_settings","library_list"]);
  invoke.mockResolvedValueOnce("文件 GDB · 1 个表");
  fireEvent.click(screen.getByRole("button",{name:"检查文件 GDB"}));
  await screen.findByText("文件 GDB · 1 个表");
  expect(invoke).toHaveBeenCalledWith("inspect_gis",{database:true});
 });
 it("requires acknowledgement and exact name before source cleanup, and separate backup confirmation",async()=>{
  render(<ProjectLibrary/>);await screen.findByRole("heading",{name:"地图项目"});
  expect(screen.getByText("确认后删除备份")).toBeDisabled();
  fireEvent.click(screen.getByText("确认迁入，清理原位置"));
  let dialog=screen.getByRole("dialog");expect(within(dialog).getByText("确认执行")).toBeDisabled();
  fireEvent.click(within(dialog).getByRole("checkbox"));expect(within(dialog).getByText("确认执行")).toBeDisabled();
  fireEvent.change(within(dialog).getByLabelText("输入项目名称确认"),{target:{value:"地图项目"}});
  fireEvent.click(within(dialog).getByText("确认执行"));
  await waitFor(()=>expect(invoke).toHaveBeenCalledWith("library_confirm_move",{id:project.id,revision:3,reviewed:true}));
  await waitFor(()=>expect(screen.getByText("确认后删除备份")).toBeEnabled());
  expect(invoke.mock.calls.some(c=>c[0]==="library_delete_backup")).toBe(false);
  fireEvent.click(screen.getByText("确认后删除备份"));dialog=screen.getByRole("dialog");
  expect(within(dialog).getByText("确认执行")).toBeDisabled();fireEvent.click(within(dialog).getByText("取消"));
  expect(invoke.mock.calls.some(c=>c[0]==="library_delete_backup")).toBe(false);
 });
 it("saves metadata locally and opens only the selected library file",async()=>{
  render(<ProjectLibrary/>);await screen.findByRole("heading",{name:"地图项目"});
  fireEvent.change(screen.getByLabelText("设计、依据和后续说明"),{target:{value:"更新设计"}});fireEvent.click(screen.getByText("保存项目说明"));
  await screen.findByText("项目说明已保存，上一版记录已保留。");
  expect(invoke).toHaveBeenCalledWith("library_update",{edit:expect.objectContaining({notes:"更新设计",revision:3})});
  fireEvent.click(screen.getAllByText("打开",{selector:"button"})[0]);
  await waitFor(()=>expect(invoke).toHaveBeenCalledWith("library_open",{id:project.id,path:"map.pdf",reveal:false}));
 });
 it("requires acknowledgement before exporting all project data",async()=>{
  render(<ProjectLibrary/>);await screen.findByRole("heading",{name:"地图项目"});
  fireEvent.click(screen.getByText("生成完整项目交付包",{selector:"button"}));const dialog=screen.getByRole("dialog");
  expect(within(dialog).getByText("确认执行")).toBeDisabled();fireEvent.click(within(dialog).getByRole("checkbox"));
  fireEvent.click(within(dialog).getByText("确认执行"));await waitFor(()=>expect(invoke).toHaveBeenCalledWith("library_export",{id:project.id}));
 });
 it("offers recovery of an interrupted import without exposing cleanup",async()=>{
  current.phase="迁入中";render(<ProjectLibrary/>);await screen.findByRole("heading",{name:"地图项目"});
  expect(screen.getByText("继续未完成的迁入")).toBeEnabled();expect(screen.getByText("确认迁入，清理原位置")).toBeDisabled();
 });
});

it("revokes reviewed cleanup consent when switching to a same-name project", async () => {
 const other = { ...structuredClone(current), id: "b".repeat(32), category: "另一个同名项目", source: "E:/synthetic/b/original",
  managed: "E:/synthetic/b/library", backup: "E:/synthetic/b/backup" };
 const originalInvoke = invoke.getMockImplementation()!;
 invoke.mockImplementation(async (command: string, args?: Record<string, unknown>) => command === "library_list"
  ? [structuredClone(current), structuredClone(other)] : originalInvoke(command, args));
 render(<ProjectLibrary />);
 await screen.findByLabelText("设计、依据和后续说明");
 fireEvent.click(screen.getByRole("button", { name: "确认迁入，清理原位置" }));
 const dialog = screen.getByRole("dialog");
 expect(dialog).toHaveTextContent(current.source); expect(dialog).toHaveTextContent(current.managed);
 expect(dialog).toHaveTextContent(current.backup);
 fireEvent.click(within(dialog).getByRole("checkbox"));
 fireEvent.change(within(dialog).getByLabelText("输入项目名称确认"), { target: { value: current.name } });
 fireEvent.click(screen.getByRole("button", { name: /另一个同名项目/ }));
 await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
 expect(invoke.mock.calls.some(call => ["library_confirm_move", "library_delete_backup", "library_export"].includes(call[0]))).toBe(false);
 fireEvent.click(screen.getByRole("button", { name: "确认迁入，清理原位置" }));
 const next = screen.getByRole("dialog");
 expect(next).toHaveTextContent(other.source);
 expect(within(next).getByRole("checkbox")).not.toBeChecked();
 expect(within(next).getByLabelText("输入项目名称确认")).toHaveValue("");
 expect(within(next).getByRole("button", { name: "确认执行" })).toBeDisabled();
});

it.each(["revision", "managed"] as const)("revokes consent when the reviewed project %s changes", async field => {
 render(<ProjectLibrary />);
 await screen.findByLabelText("设计、依据和后续说明");
 fireEvent.click(screen.getByRole("button", { name: "确认迁入，清理原位置" }));
 const dialog = screen.getByRole("dialog");
 fireEvent.click(within(dialog).getByRole("checkbox"));
 fireEvent.change(within(dialog).getByLabelText("输入项目名称确认"), { target: { value: current.name } });
 current = field === "revision" ? { ...current, revision: current.revision + 1 } : { ...current, managed: "E:/synthetic/changed/library" };
 fireEvent.click(screen.getByRole("button", { name: "刷新" }));
 await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
 expect(invoke.mock.calls.some(call => ["library_confirm_move", "library_delete_backup", "library_export"].includes(call[0]))).toBe(false);
 await screen.findByText("项目或存放位置已变化，请重新核对后确认。");
});

it("keeps unsaved notes and blocks storage selection until they are saved", async () => {
 render(<ProjectLibrary />);
 const notes = await screen.findByLabelText("设计、依据和后续说明");
 fireEvent.change(notes, { target: { value: "尚未保存的新说明" } });
 const libraryButton = screen.getByRole("button", { name: "选择项目库位置" });
 expect(libraryButton).toBeDisabled();
 expect(screen.getByRole("button", { name: "选择备份位置" })).toBeDisabled();
 fireEvent.click(libraryButton);
 expect(screen.getByLabelText("设计、依据和后续说明")).toHaveValue("尚未保存的新说明");
 expect(invoke.mock.calls.some(call => call[0] === "library_configure")).toBe(false);
 expect(screen.getByRole("button", { name: "保存项目说明" })).toBeEnabled();
});

it("does not reload projects when the storage dialog returns unchanged settings", async () => {
 const originalInvoke = invoke.getMockImplementation()!;
 invoke.mockImplementation(async (command: string, args?: Record<string, unknown>) => command === "library_configure"
  ? { library: "E:/library", backup: "F:/backup" } : originalInvoke(command, args));
 render(<ProjectLibrary />);
 await screen.findByLabelText("设计、依据和后续说明");
 fireEvent.click(screen.getByRole("button", { name: "选择项目库位置" }));
 await waitFor(() => expect(screen.getByRole("button", { name: "选择项目库位置" })).toBeEnabled());
 expect(invoke).toHaveBeenCalledWith("library_configure", { kind: "library" });
 expect(invoke.mock.calls.filter(call => call[0] === "library_list")).toHaveLength(1);
 expect(screen.getByLabelText("设计、依据和后续说明")).toHaveValue(project.notes);
});
