import type { IconData } from "../../components/icon/icon.js";

export const ServiceAccount: IconData = [
  ["circle", { cx: 6.4, cy: 4.28, r: 3.07 }, "body"],
  ["path", { d: "M6.6 9.77H5a3.43 3.43 0 0 0-3.43 3.43c0 .89 .71 1.6 1.6 1.6H6.6" }, "body"],
  // Without a line it shows in the filled form alone, where it closes the shoulders between their two round ends.
  ["path", { d: "M6 9.77h1.2v5.03H6z", strokeWidth: 0 }, "body"],
  ["circle", { cx: 11.8, cy: 11.75, r: 2 }],
  [
    "path",
    {
      d: "M11.8 9.75V8.6M13.21 10.34l.82-.82M13.8 11.75h1.15M13.21 13.16l.82 .82M11.8 13.75v1.15M10.39 13.16l-.82 .82M9.8 11.75H8.65M10.39 10.34l-.82-.82",
    },
  ],
];
