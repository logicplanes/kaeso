import ts from "typescript";

/** The English texts a component's code asks a translation for: every string given to `t()` or as `docsText`'s second argument. */
export function interfaceTexts(code) {
  const found = new Set();
  const collect = (node) => {
    if (ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node)) found.add(node.text.replace(/\s+/g, " ").trim());
    else if (ts.isConditionalExpression(node)) [node.whenTrue, node.whenFalse].forEach(collect);
  };
  const visit = (node) => {
    if (ts.isCallExpression(node) && ts.isIdentifier(node.expression)) {
      const text = { t: node.arguments[0], docsText: node.arguments[1] }[node.expression.text];
      if (text) collect(text);
    }
    ts.forEachChild(node, visit);
  };
  visit(ts.createSourceFile("component.tsx", code, ts.ScriptTarget.Latest, true, ts.ScriptKind.TSX));
  return [...found];
}
