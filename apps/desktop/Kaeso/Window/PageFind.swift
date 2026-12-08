import WebKit

struct FindMatches: Equatable, Sendable {
    var total: Int
    var current: Int?

    var summary: String {
        guard total > 0 else { return String(localized: "Not found") }
        guard let current else { return String(localized: "\(total) matches") }
        return String(localized: "\(current) of \(total) matches")
    }
}

// WKWebView's find says only whether something matched, so the page counts the matches itself, the way WebKit's find
// reads it, and takes the current one from the selection WebKit's find leaves on it.
@MainActor
enum PageFind {
    // A world of its own, so the page's scripts can neither see the count nor change how it is made.
    static let world = WKContentWorld.world(name: "app.kaeso.find")

    static func count(_ text: String, in webView: WKWebView, _ done: @escaping @MainActor (FindMatches?) -> Void) {
        webView.callAsyncJavaScript(countScript, arguments: ["query": text], in: nil, in: world) { result in
            guard case .success(let value) = result, let numbers = value as? [NSNumber], numbers.count == 2 else { return done(nil) }
            let current = numbers[1].intValue
            done(FindMatches(total: numbers[0].intValue, current: current > 0 ? current : nil))
        }
    }

    // Calls back with true once the page's text has changed, and with false when the watch ends without a change:
    // it was stopped, another watch replaced it, or the page went away.
    static func watch(_ webView: WKWebView, _ changed: @escaping @MainActor (Bool) -> Void) {
        webView.callAsyncJavaScript(watchScript, arguments: [:], in: nil, in: world) { result in
            guard case .success(let value) = result else { return changed(false) }
            changed(value as? String == "changed")
        }
    }

    static func stopWatching(_ webView: WKWebView) {
        webView.callAsyncJavaScript("window.kaesoFind?.stop?.('stopped'); return true;", arguments: [:], in: nil, in: world, completionHandler: nil)
    }

    // WebKit's find marks the match it selects with the find highlight and draws its text in black, whatever the page's
    // ::selection says, but paints the page's selection over the highlight: under the console's ink in light mode the
    // match reads black on black. While the bar is open the selection takes the highlight's colors, as Safari's find does.
    static func highlight(_ webView: WKWebView) {
        webView.callAsyncJavaScript(highlightScript, arguments: ["open": true], in: nil, in: world, completionHandler: nil)
    }

    // The match WebKit marked stays marked after the bar closes, so it keeps those colors until the selection leaves it.
    static func release(_ webView: WKWebView) {
        webView.callAsyncJavaScript(highlightScript, arguments: ["open": false], in: nil, in: world, completionHandler: nil)
    }

    // WebKit's find compares the rendered text: hidden text, alt text and menus' options don't count, the text of fields and
    // open shadow roots does, and a match never runs from one block, table cell or line break into the next. It ignores
    // case, and an unaccented letter matches its accented forms too, as do straight and curly quotes, a no-break space and
    // a space, and a ligature and its letters; ss matches ß, and a soft hyphen is skipped.
    private static let countScript = #"""
    const separator = '\u0000';
    const fieldTypes = new Set(['text', 'search', 'email', 'url', 'tel', 'number']);
    const unsearched = new Set(['SELECT', 'OPTION', 'IFRAME', 'OBJECT', 'EMBED', 'VIDEO', 'AUDIO', 'CANVAS', 'IMG', 'PICTURE', 'SCRIPT', 'STYLE', 'TEMPLATE', 'NOSCRIPT', 'HEAD']);
    const svg = 'http://www.w3.org/2000/svg';
    const unsearchedSVG = new Set(['title', 'desc', 'metadata', 'defs', 'symbol', 'clipPath', 'mask', 'pattern', 'marker', 'filter', 'linearGradient', 'radialGradient', 'style', 'script']);
    const quotes = { '‘': "'", '’': "'", '‛': "'", '′': "'", '“': '"', '”': '"', '„': '"', '″': '"' };
    const mark = /\p{M}/u;
    const sharpS = /[ßẞ]/.test(query);

    const units = { base: [], marks: [], node: [], offset: [] };
    let spaced = true;

    function push(base, node, offset) {
      if (!sharpS && base === 'ß') {
        push('s', node, offset);
        push('s', node, offset);
        return;
      }
      units.base.push(base);
      units.marks.push('');
      units.node.push(node);
      units.offset.push(offset);
    }

    function addChar(char, node, offset) {
      const code = char.codePointAt(0);
      if (code < 128) return push(char.toLowerCase(), node, offset);
      if (char === '­') return;
      const folded = quotes[char] ?? (char === ' ' ? ' ' : char);
      for (const part of folded.normalize('NFKD')) {
        if (mark.test(part)) {
          if (units.base.length && units.node[units.base.length - 1] === node) units.marks[units.base.length - 1] += part;
          continue;
        }
        for (const lower of part.toLowerCase().normalize('NFKD')) {
          if (mark.test(lower)) {
            if (units.base.length) units.marks[units.base.length - 1] += lower;
          } else {
            push(lower, node, offset);
          }
        }
      }
    }

    function addText(text, node, collapse, keepBreaks) {
      let offset = 0;
      for (const char of text) {
        const collapsible = char === ' ' || char === '\t' || char === '\n' || char === '\r' || char === '\f';
        if (collapse && collapsible && !(keepBreaks && char === '\n')) {
          if (!spaced) push(' ', node, offset);
          spaced = true;
        } else {
          addChar(char, node, offset);
          spaced = char === '\n';
        }
        offset += char.length;
      }
    }

    function boundary() {
      if (units.base.length && units.base[units.base.length - 1] !== separator) push(separator, null, 0);
      spaced = true;
    }

    function addTextNode(node) {
      const owner = node.parentElement ?? node.parentNode?.host;
      if (!owner) return;
      const style = getComputedStyle(owner);
      if (style.visibility !== 'visible') return;
      const collapse = style.whiteSpaceCollapse ?? style.whiteSpace;
      const preserved = /^(preserve|break-spaces|preserve-spaces|pre|pre-wrap)$/.test(collapse);
      addText(node.data, node, !preserved, /^(preserve-breaks|pre-line)$/.test(collapse));
    }

    function addField(field) {
      if (field.localName === 'input' && !fieldTypes.has(field.type)) return;
      const style = getComputedStyle(field);
      if (style.display === 'none' || style.visibility !== 'visible') return;
      boundary();
      addText(field.value, field, false, false);
      boundary();
    }

    const shadowRoots = [];

    function walk(node) {
      if (node.nodeType === Node.TEXT_NODE) return addTextNode(node);
      if (node.nodeType !== Node.ELEMENT_NODE) return;
      if (node.localName === 'input' || node.localName === 'textarea') return addField(node);
      if (unsearched.has(node.tagName) || (node.namespaceURI === svg && unsearchedSVG.has(node.localName))) return;
      if (node.localName === 'br') return boundary();
      const display = getComputedStyle(node).display;
      if (display === 'none') return;
      const svgText = node.namespaceURI === svg && node.localName === 'text';
      const block = svgText || !(display.startsWith('inline') || display === 'contents' || display.startsWith('ruby'));
      if (block) boundary();
      let children = node.childNodes;
      if (node.shadowRoot) {
        shadowRoots.push(node.shadowRoot);
        children = node.shadowRoot.childNodes;
      } else if (node.localName === 'slot') {
        const assigned = node.assignedNodes();
        if (assigned.length) children = assigned;
      }
      for (const child of children) walk(child);
      if (block) boundary();
    }

    if (document.body) walk(document.body);

    const pattern = { base: [], marks: [] };
    {
      const saved = units.base.length;
      addText(query.replaceAll(separator, ''), null, false, false);
      pattern.base = units.base.splice(saved);
      pattern.marks = units.marks.splice(saved);
      units.node.splice(saved);
      units.offset.splice(saved);
    }

    const matches = [];
    const length = pattern.base.length;
    if (length) {
      const last = units.base.length - length;
      for (let i = 0; i <= last; i++) {
        let j = 0;
        while (j < length && units.base[i + j] === pattern.base[j] && (!pattern.marks[j] || units.marks[i + j] === pattern.marks[j])) j++;
        if (j === length) {
          matches.push({ node: units.node[i], offset: units.offset[i] });
          i += length - 1;
        }
      }
    }

    let current = 0;
    const selection = getSelection();
    if (selection && selection.rangeCount) {
      let range = selection.getRangeAt(0);
      if (shadowRoots.length && selection.getComposedRanges) {
        try {
          range = selection.getComposedRanges({ shadowRoots })[0] ?? range;
        } catch {
          try { range = selection.getComposedRanges(...shadowRoots)[0] ?? range; } catch {}
        }
      }
      const container = range.startContainer;
      const start = range.startOffset;
      const field = container.nodeType === Node.ELEMENT_NODE ? container.childNodes[start] : null;
      const index = matches.findIndex((match) =>
        (match.node === container && match.offset === start) ||
        (field && match.node === field && 'selectionStart' in field && match.offset === field.selectionStart));
      current = index + 1;
    }
    return [matches.length, current];
    """#

    // A constructed sheet, which the console's content security policy allows, and no attribute on the page, which the
    // watch would take for a change of its text.
    private static let highlightScript = #"""
    const state = window.kaesoFind ??= {};
    if (!state.sheet) {
      state.sheet = new CSSStyleSheet();
      state.sheet.replaceSync('::selection { background-color: Mark; color: MarkText; }');
    }
    const adopt = (on) => {
      const others = document.adoptedStyleSheets.filter((sheet) => sheet !== state.sheet);
      document.adoptedStyleSheets = on ? [...others, state.sheet] : others;
    };
    if (state.follow) document.removeEventListener('selectionchange', state.follow);
    state.follow = null;
    const selection = getSelection();
    if (open || !selection || !selection.rangeCount || selection.isCollapsed) {
      adopt(open);
      return true;
    }
    const range = selection.getRangeAt(0);
    const match = [range.startContainer, range.startOffset, range.endContainer, range.endOffset];
    state.follow = () => {
      const now = getSelection();
      const here = now && now.rangeCount ? now.getRangeAt(0) : null;
      if (here && [here.startContainer, here.startOffset, here.endContainer, here.endOffset].every((part, i) => part === match[i])) return;
      document.removeEventListener('selectionchange', state.follow);
      state.follow = null;
      adopt(false);
    };
    document.addEventListener('selectionchange', state.follow);
    return true;
    """#

    // Text changes in bursts, as when a list renders, so the page answers once, a moment after the first change.
    private static let watchScript = #"""
    const state = window.kaesoFind ??= {};
    state.stop?.('replaced');
    return await new Promise((resolve) => {
      let timer = 0;
      const changed = () => { if (!timer) timer = setTimeout(() => finish('changed'), 200); };
      const observer = new MutationObserver(changed);
      const finish = (reason) => {
        observer.disconnect();
        document.removeEventListener('input', changed, true);
        clearTimeout(timer);
        if (state.stop === finish) state.stop = null;
        resolve(reason);
      };
      state.stop = finish;
      observer.observe(document, { subtree: true, childList: true, characterData: true, attributes: true });
      document.addEventListener('input', changed, true);
    });
    """#
}
