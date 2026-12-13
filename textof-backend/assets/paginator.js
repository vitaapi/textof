// TEXTOF page overflow paginator.
//
// The renderer compiles this file into every generated HTML document. CSS can
// describe page breaks for printing, but browsers on screen do not fragment an
// element just because it is taller than a sheet. This script moves the
// overflowing part of a page into additional A4-like sheets, renumbers the
// page footers, and repairs the generated table of contents.
//
// The split sheets are also what the browser prints, so the printed page
// numbers and the contents stay in agreement. Without JavaScript the sheets
// simply grow and printing still uses the browser's native pagination.

(function () {
  "use strict";

  const PAGINATED = "textof-paginated";
  const OVERFLOW = "textof-page-overflow";
  const SPLIT = "textof-split-continuation";
  const MAX_SPLITS = 1000;
  // Do not hold the whole document behind one slow or unreachable image.
  const IMAGE_WAIT_MS = 10000;
  const main = document.getElementById("textof-root");

  if (!main) {
    return;
  }

  const INLINE = {
    A: 1, ABBR: 1, B: 1, BDI: 1, BDO: 1, BR: 1, BUTTON: 1, CITE: 1,
    CODE: 1, DATA: 1, DEL: 1, DFN: 1, EM: 1, I: 1, IMG: 1, INPUT: 1,
    INS: 1, KBD: 1, LABEL: 1, MARK: 1, Q: 1, S: 1, SAMP: 1, SELECT: 1,
    SMALL: 1, SPAN: 1, STRONG: 1, SUB: 1, SUP: 1, TEXTAREA: 1, TIME: 1,
    U: 1, VAR: 1, WBR: 1
  };

  const UNSPLITTABLE = {
    H1: 1, H2: 1, H3: 1, H4: 1, H5: 1, H6: 1,
    THEAD: 1, TBODY: 1, TFOOT: 1, TR: 1,
    FIGURE: 1, IMG: 1, SVG: 1, VIDEO: 1, CANVAS: 1, HR: 1
  };

  // Blocks that are worth splitting inside when they cross a sheet boundary.
  // Their own children can move as units (list items, table rows, paragraphs),
  // so the current sheet keeps the part that fits. Leaf blocks such as `P` and
  // `LI` are moved whole instead of being cut through their text.
  const SPLITTABLE_CONTAINER = {
    ARTICLE: 1, ASIDE: 1, BLOCKQUOTE: 1, DIV: 1, DL: 1,
    NAV: 1, OL: 1, SECTION: 1, TABLE: 1, UL: 1
  };

  // Top-level sheets, in document order.
  function pages() {
    return Array.from(main.querySelectorAll(":scope > .textof-page"));
  }

  function meaningful(node) {
    if (!node) {
      return false;
    }
    if ((node.textContent || "").replace(/\s+/g, "").length > 0) {
      return true;
    }
    let selector = "img,svg,video,canvas,iframe,input,br,hr,table,pre";
    return !!(node.querySelector && node.querySelector(selector));
  }

  function textNodes(root) {
    let nodes = [];
    let walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT, {
      acceptNode: function (node) {
        if (!node.nodeValue) {
          return NodeFilter.FILTER_REJECT;
        }
        let parent = node.parentElement;
        if (parent && (parent.tagName === "SCRIPT" || parent.tagName === "STYLE")) {
          return NodeFilter.FILTER_REJECT;
        }
        return NodeFilter.FILTER_ACCEPT;
      }
    });
    let node;
    while ((node = walker.nextNode())) {
      nodes.push(node);
    }
    return nodes;
  }

  function locate(nodes, index) {
    if (nodes.length === 0) {
      return null;
    }

    let remaining = index;
    for (let i = 0; i < nodes.length; i++) {
      let length = nodes[i].nodeValue.length;
      if (remaining <= length) {
        return [nodes[i], remaining];
      }
      remaining -= length;
    }
    let last = nodes[nodes.length - 1];
    return [last, last.nodeValue.length];
  }

  function prefixBottom(block, nodes, index) {
    let position = locate(nodes, index);
    let range = document.createRange();
    range.selectNodeContents(block);
    range.setEnd(position[0], position[1]);
    return range.getBoundingClientRect().bottom;
  }

  function blockChildren(block) {
    let children = [];
    for (let i = 0; i < block.children.length; i++) {
      let child = block.children[i];
      if (!INLINE[child.tagName]) {
        children.push(child);
      }
    }
    return children;
  }

  function cloneBlock(block) {
    let clone = block.cloneNode(false);
    clone.classList.add(SPLIT);
    // A continuation must not duplicate an element id from the first part.
    if (clone.id) {
      clone.removeAttribute("id");
    }
    return clone;
  }

  function splitByText(block, limit) {
    let nodes = textNodes(block);
    if (nodes.length === 0) {
      return null;
    }

    let text = "";
    for (let i = 0; i < nodes.length; i++) {
      text += nodes[i].nodeValue;
    }
    if (!text.replace(/\s+/g, "")) {
      return null;
    }

    let low = 0;
    let high = text.length;
    while (low < high) {
      let mid = Math.ceil((low + high) / 2);
      if (prefixBottom(block, nodes, mid) <= limit + 0.5) {
        low = mid;
      } else {
        high = mid - 1;
      }
    }

    let split = low;
    if (split <= 0) {
      return null;
    }

    let before = text.slice(0, split);
    let match;
    if (block.tagName === "PRE") {
      match = before.match(/\n[^\n]*$/);
      if (match && match.index > 0) {
        split = match.index + 1;
      }
    } else {
      match = before.match(/\s+\S*$/);
      if (match && match.index > 0) {
        split = match.index;
      }
    }
    if (split <= 0) {
      return null;
    }

    let position = locate(nodes, split);
    if (!position) {
      return null;
    }
    let range = document.createRange();
    range.setStart(position[0], position[1]);
    range.setEnd(block, block.childNodes.length);
    let fragment = range.extractContents();

    if (!meaningful(fragment) || !meaningful(block)) {
      block.appendChild(fragment);
      return null;
    }

    let clone = cloneBlock(block);
    clone.appendChild(fragment);
    return clone;
  }

  function splitByChildren(block, children, limit) {
    let index = -1;
    for (let i = 0; i < children.length; i++) {
      if (children[i].getBoundingClientRect().bottom > limit + 0.5) {
        index = i;
        break;
      }
    }
    if (index === -1) {
      return null;
    }

    if (index === 0) {
      let remainder = splitOversized(children[0], limit);
      if (!remainder) {
        return null;
      }
      let nested = cloneBlock(block);
      nested.appendChild(remainder);
      for (let j = 1; j < children.length; j++) {
        nested.appendChild(children[j]);
      }
      return nested;
    }

    // A long table of contents is one `nav` holding a heading and a list.
    // Moving the whole list to the next sheet would leave the heading alone on
    // a mostly empty page, so split a container at the boundary and keep the
    // fitting part on the current sheet.
    let child = children[index];
    if (SPLITTABLE_CONTAINER[child.tagName]) {
      let remainder = splitOversized(child, limit);
      if (remainder) {
        let nested = cloneBlock(block);
        nested.appendChild(remainder);
        for (let j = index + 1; j < children.length; j++) {
          nested.appendChild(children[j]);
        }
        return nested;
      }
    }

    let clone = cloneBlock(block);
    for (let k = index; k < children.length; k++) {
      clone.appendChild(children[k]);
    }
    return clone;
  }

  function tableDataRows(table) {
    let rows = [];
    for (let i = 0; i < table.rows.length; i++) {
      let row = table.rows[i];
      let parent = row.parentElement;
      if (parent && parent.tagName !== "THEAD" && parent.tagName !== "TFOOT") {
        rows.push(row);
      }
    }
    return rows;
  }

  function splitTable(table, limit) {
    let rows = tableDataRows(table);
    if (rows.length < 2) {
      return null;
    }

    let index = -1;
    for (let i = 0; i < rows.length; i++) {
      if (rows[i].getBoundingClientRect().bottom > limit + 0.5) {
        index = i;
        break;
      }
    }
    // The first body row does not fit on a fresh sheet, so split its cells
    // instead of trying to move whole rows.
    if (index <= 0) {
      return null;
    }

    let clone = table.cloneNode(false);
    clone.classList.add(SPLIT);
    if (clone.id) {
      clone.removeAttribute("id");
    }

    for (let c = 0; c < table.children.length; c++) {
      if (table.children[c].tagName === "COLGROUP") {
        clone.appendChild(table.children[c].cloneNode(true));
      }
    }

    if (table.tHead) {
      clone.appendChild(table.tHead.cloneNode(true));
    } else if (rows[0].querySelector("th")) {
      let head = rows[0].parentNode.cloneNode(false);
      head.appendChild(rows[0].cloneNode(true));
      clone.appendChild(head);
    }

    let body = document.createElement("tbody");
    for (let r = index; r < rows.length; r++) {
      body.appendChild(rows[r]);
    }
    clone.appendChild(body);

    if (table.tFoot) {
      clone.appendChild(table.tFoot.cloneNode(true));
    }

    return clone;
  }

  function splitOversized(block, limit) {
    if (UNSPLITTABLE[block.tagName]) {
      return null;
    }

    let rect = block.getBoundingClientRect();
    if (rect.bottom <= limit + 0.5 || rect.top >= limit - 0.5) {
      return null;
    }

    if (block.tagName === "TABLE") {
      return splitTable(block, limit);
    }

    let children = blockChildren(block);
    if (children.length > 0) {
      return splitByChildren(block, children, limit);
    }
    return splitByText(block, limit);
  }

  function contentBottom(content) {
    let style = window.getComputedStyle(content);
    let padding = parseFloat(style.paddingBottom) || 0;
    return content.getBoundingClientRect().top + content.clientTop +
      content.clientHeight - padding;
  }

  function createContinuation(page) {
    let section = document.createElement("section");
    section.className = page.className;
    section.classList.remove(OVERFLOW);
    section.setAttribute("data-page", page.getAttribute("data-page") || "");

    let source = page.querySelector(":scope > .textof-document");
    if (source) {
      section.appendChild(source.cloneNode(false));
    }

    let footer = page.querySelector(":scope > .textof-page-number");
    if (footer) {
      let clone = footer.cloneNode(false);
      clone.textContent = "";
      clone.removeAttribute("aria-label");
      section.appendChild(clone);
    }

    page.parentNode.insertBefore(section, page.nextSibling);
    return section;
  }

  function splitPageOnce(page) {
    let content = page.querySelector(":scope > .textof-document");
    if (!content) {
      return null;
    }

    let limit = contentBottom(content);
    let children = [];
    for (let i = 0; i < content.children.length; i++) {
      children.push(content.children[i]);
    }
    if (children.length === 0) {
      return null;
    }

    let index = -1;
    for (let j = 0; j < children.length; j++) {
      if (children[j].getBoundingClientRect().bottom > limit + 0.5) {
        index = j;
        break;
      }
    }
    if (index === -1) {
      return null;
    }

    let block = children[index];
    let remainder = splitOversized(block, limit);
    if (remainder) {
      let continuation = createContinuation(page);
      let target = continuation.querySelector(":scope > .textof-document");
      target.appendChild(remainder);
      for (let k = index + 1; k < children.length; k++) {
        target.appendChild(children[k]);
      }
      return continuation;
    }

    if (index > 0) {
      let moved = createContinuation(page);
      let destination = moved.querySelector(":scope > .textof-document");
      for (let m = index; m < children.length; m++) {
        destination.appendChild(children[m]);
      }
      return moved;
    }

    return "overflow";
  }

  function paginatePage(page) {
    if (page.classList.contains("textof-title-page")) {
      let content = page.querySelector(":scope > .textof-document");
      if (content && content.scrollHeight > content.clientHeight + 1) {
        page.classList.add(OVERFLOW);
      }
      return;
    }

    let current = page;
    let splits = 0;
    while (current && splits < MAX_SPLITS) {
      splits += 1;
      let result = splitPageOnce(current);
      if (result === null) {
        return;
      }
      if (result === "overflow") {
        current.classList.add(OVERFLOW);
        return;
      }
      current = result;
    }
  }

  function renumber() {
    let sheets = pages();

    for (let j = 0; j < sheets.length; j++) {
      let number = String(j + 1);
      sheets[j].setAttribute("data-page", number);
      let footer = sheets[j].querySelector(":scope > .textof-page-number");
      if (footer) {
        footer.textContent = number;
        footer.setAttribute("aria-label", "Page " + number);
      }
    }

    let links = main.querySelectorAll(".textof-toc-entry a[href^='#']");
    for (let k = 0; k < links.length; k++) {
      let link = links[k];
      let id = link.getAttribute("href").slice(1);
      try {
        id = decodeURIComponent(id);
      } catch (error) {
        // Keep the raw fragment when it is not percent-encoded.
      }
      let target = document.getElementById(id);
      let section = target && target.closest(".textof-page");
      let pageIndex = section ? sheets.indexOf(section) : -1;
      if (pageIndex === -1) {
        continue;
      }
      let label = link.querySelector(".textof-toc-page");
      if (label) {
        label.textContent = String(pageIndex + 1);
      }
    }
  }

  function paginate() {
    if (document.body.classList.contains(PAGINATED)) {
      return;
    }

    document.body.classList.add(PAGINATED);
    // Force a layout so every sheet already has its final height.
    void main.offsetHeight;

    let sheets = pages();
    for (let j = 0; j < sheets.length; j++) {
      if (sheets[j].isConnected) {
        paginatePage(sheets[j]);
      }
    }
    renumber();
  }

  function whenReady() {
    let waiting = Array.from(document.images, (image) => {
      if (image.complete) {
        return null;
      }
      return new Promise((resolve) => {
        image.addEventListener("load", resolve, { once: true });
        image.addEventListener("error", resolve, { once: true });
      });
    }).filter((promise) => promise !== null);

    Promise.race([
      Promise.all(waiting),
      new Promise((resolve) => {
        window.setTimeout(resolve, IMAGE_WAIT_MS);
      }),
    ])
      .then(() => {
        return document.fonts && document.fonts.ready ? document.fonts.ready : null;
      })
      .then(paginate);
  }

  window.addEventListener("beforeprint", function () {
    // Printing may start before the load handler has finished waiting for
    // fonts and images. Paginate synchronously so the printed contents page
    // numbers match the printed pages instead of the raw Markdown blocks.
    if (!document.body.classList.contains(PAGINATED)) {
      paginate();
    }
  });

  if (document.readyState === "complete") {
    whenReady();
  } else {
    window.addEventListener("load", whenReady, { once: true });
  }
})();
