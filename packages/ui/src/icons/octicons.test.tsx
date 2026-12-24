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

const octicons = async (): Promise<Record<string, IconData>> => import("./octicons.js");

describe("the entry `octicons`", () => {
  it("exports every name it was published with, and no other", async () => {
    expect(Object.keys(await octicons()).sort()).toEqual([...PUBLISHED].sort());
  });

  it("is published, with its types", async () => {
    const { exports } = await import("../../package.json");
    expect(exports["./octicons"]).toEqual({ types: "./dist/types/icons/octicons.d.ts", import: "./dist/octicons.js" });
  });

  it("draws each name with one of Kaeso's drawings, its own where the name stayed", async () => {
    const ours: Record<string, IconData> = drawings;
    const old = await octicons();
    for (const name of PUBLISHED) {
      const icon = old[name]!;
      expect(Object.values(ours), name).toContain(icon);
      if (ours[name]) expect(icon, name).toBe(ours[name]);
      const { container } = render(<Icon icon={icon} />);
      expect(container.querySelector("svg")?.childElementCount, name).toBeGreaterThan(0);
    }
  });
});
