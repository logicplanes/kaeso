import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  AppSidebarSectionAction: {
    description: "The one button on the line of an app sidebar's heading: it does one thing, or opens a menu of several.",
    props: {
      icon: "Its picture, usually `icons.add`.",
      label: "What it does, read by screen readers and shown in its tooltip, such as “Create key”.",
      onClick: "The one thing it does. Give it `children` instead where there are several.",
      children: "The menu it opens, as `Menu.Item`s.",
    },
  },
} satisfies ComponentDocs;
