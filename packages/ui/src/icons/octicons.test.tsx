import { render } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { Icon, type IconData } from "../components/icon/icon.js";
import * as drawings from "./drawings.js";

// Written out, not read from the module: every name the entry was published with, which patch releases keep.
const PUBLISHED = [
  "Agent",
  "Alert",
  "Apps",
  "ArrowBoth",
  "ArrowDown",
  "ArrowRight",
  "ArrowSwitch",
  "ArrowUp",
  "ArrowUpRight",
  "Bell",
  "Broadcast",
  "Calendar",
  "Check",
  "CheckCircle",
  "Checklist",
  "ChevronDown",
  "ChevronLeft",
  "ChevronRight",
  "ChevronUp",
  "Clock",
  "Code",
  "CodeSquare",
  "Copy",
  "Cpu",
  "CreditCard",
  "Dash",
  "Dashboard",
  "Database",
  "DeviceDesktop",
  "Devices",
  "Download",
  "Eye",
  "EyeClosed",
  "File",
  "FileDirectory",
  "Filter",
  "Gear",
  "GitBranch",
  "GitCompare",
  "Globe",
  "Graph",
  "GraphBarHorizontal",
  "Home",
  "IdBadge",
  "Image",
  "Info",
  "KebabHorizontal",
  "Key",
  "KeyAsterisk",
  "Keyboard",
  "Law",
  "Link",
  "LinkExternal",
  "ListUnordered",
  "Lock",
  "Log",
  "Loop",
  "Mail",
  "MarkGithub",
  "Maximize",
  "Meter",
  "Microphone",
  "Minimize",
  "Moon",
  "Note",
  "Organization",
  "Package",
  "PackageDependencies",
  "Paperclip",
  "Pencil",
  "People",
  "Person",
  "Plug",
  "Plus",
  "Question",
  "Redo",
  "Search",
  "Server",
  "ShieldCheck",
  "SidebarLeft",
  "SidebarRight",
  "SignOut",
  "Sliders",
  "SortDesc",
  "SquareFill",
  "Stack",
  "Stop",
  "Sun",
  "Switcher",
  "Sync",
  "Tag",
  "Terminal",
  "ThreeBars",
  "Tools",
  "Trash",
  "Undo",
  "Unmute",
  "Upload",
  "Webhook",
  "Workflow",
  "X",
];

// The names whose drawing has another one now.
const RENAMED: Record<string, keyof typeof drawings> = {
  Apps: "Board",
  ArrowBoth: "Gateway",
  ArrowSwitch: "Swap",
  Checklist: "Clipboard",
  Cpu: "Bulb",
  CreditCard: "Card",
  Dash: "Minus",
  Dashboard: "Overview",
  DeviceDesktop: "Monitor",
  FileDirectory: "Folder",
  GitBranch: "Condition",
  GitCompare: "Split",
  Graph: "Trend",
  GraphBarHorizontal: "Bars",
  IdBadge: "Badge",
  KebabHorizontal: "More",
  KeyAsterisk: "ProviderKey",
  Law: "Scales",
  LinkExternal: "OpenExternal",
  ListUnordered: "List",
  Loop: "Retry",
  Maximize: "Expand",
  Meter: "Gauge",
  Minimize: "Collapse",
  Organization: "Building",
  Package: "Model",
  PackageDependencies: "Update",
  ShieldCheck: "Shield",
  SidebarLeft: "PanelLeft",
  SidebarRight: "PanelRight",
  SortDesc: "Sort",
  SquareFill: "StopSquare",
  Stop: "Octagon",
  Sync: "Refresh",
  ThreeBars: "Menu",
  Tools: "Wrench",
  Unmute: "Speaker",
  Workflow: "Route",
  X: "Close",
};

const octicons = async (): Promise<Record<string, IconData>> => import("./octicons.js");

describe("the entry `octicons`", () => {
  it("exports every name it was published with, and no other", async () => {
    expect(Object.keys(await octicons()).sort()).toEqual([...PUBLISHED].sort());
  });

  it("is published, with its types", async () => {
    const { exports } = await import("../../package.json");
    expect(exports["./octicons"]).toEqual({ types: "./dist/types/icons/octicons.d.ts", import: "./dist/octicons.js" });
  });

  it("draws each name with the drawing that took its place", async () => {
    const old = await octicons();
    for (const name of PUBLISHED) {
      expect(old[name], name).toBe(drawings[RENAMED[name] ?? (name as keyof typeof drawings)]);
      const { container } = render(<Icon icon={old[name]!} />);
      expect(container.querySelector("svg")?.childElementCount, name).toBeGreaterThan(0);
    }
  });
});
