const HEADING = /^h[2-4]$/;

/** Every heading of a guide is a link to itself, so its address can be passed on. Runs once the headings have their ids. */
export function headingLinks() {
  return (tree) => {
    const visit = (node) => {
      if (node.type === "element" && HEADING.test(node.tagName) && node.properties?.id) {
        node.children = [{ type: "element", tagName: "a", properties: { href: `#${node.properties.id}`, className: ["k-heading"] }, children: node.children }];
        return;
      }
      for (const child of node.children ?? []) visit(child);
    };
    visit(tree);
  };
}
