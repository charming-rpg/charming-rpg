// Values as the language writes them: text, numbers and lists, and the cells of a
// CSV file.


export const hclString = (text) =>
  `"${text
    .replace(/\\/g, "\\\\")
    .replace(/"/g, '\\"')
    .replace(/\n/g, "\\n")
    .replace(/\$\{/g, "$${")
    .replace(/%\{/g, "%%{")}"`;

/** HCL's quoted text as its text, or null if it is not simply that. */
export const unquoted = (value) => {
  // Long text written as a heredoc is text too, unless it works a value
  // out, with `${...}` or `%{...}`
  if (value.startsWith("<<")) {
    const doc = heredoc(value);
    if (!doc || /(^|[^$])\$\{|(^|[^%])%\{/.test(doc.text)) {
      return null;
    }
    return doc.text.replace(/\$\$\{/g, "${").replace(/%%\{/g, "%{");
  }
  if (!/^"([^"\\$%]|\\.|\$(?!\{)|%(?!\{)|\$\$\{|%%\{)*"$/.test(value)) {
    return null;
  }
  try {
    return JSON.parse(value.replace(/\$\$\{/g, "${").replace(/%%\{/g, "%{"));
  } catch {
    return null;
  }
};

/** A cell of a CSV file as CSV writes it. */
/** A heredoc, `<<-EOT` to `EOT`, as HCL writes long text: its marker,
 * whether `<<-` takes its indent off, the indent taken, the indent of
 * its end, and its text, the lines between with that indent off. Null
 * for anything else. */
const heredoc = (value) => {
  const head = /^<<(-?)([A-Za-z_][\w-]*)[ \t]*\r?\n/.exec(value);
  if (!head) {
    return null;
  }
  const lines = value.slice(head[0].length).replace(/\r\n/g, "\n").split("\n");
  while (lines.length && lines[lines.length - 1].trim() === "") {
    lines.pop();
  }
  const end = lines.pop();
  if (end?.trim() !== head[2]) {
    return null;
  }
  const indented = head[1] === "-";
  const lead = (line) => line.match(/^[ \t]*/)[0].length;
  const widths = lines.filter((l) => l.trim()).map(lead);
  const cut = indented && widths.length ? Math.min(...widths) : 0;
  return {
    marker: head[2],
    indented,
    cut,
    end: end.match(/^[ \t]*/)[0],
    text: lines.map((l) => l.slice(Math.min(cut, lead(l)))).join("\n"),
  };
};

/** Text as the language writes it in place of `was`: a heredoc as it
 * was, with its marker and indent, so the file keeps its form; else in
 * quotes. */
export const hclText = (text, was) => {
  const doc = typeof was === "string" ? heredoc(was) : null;
  if (!doc) {
    return hclString(text);
  }
  const pad = " ".repeat(doc.cut);
  const lines = text
    .replace(/\$\{/g, "$${")
    .replace(/%\{/g, "%%{")
    .split("\n")
    .map((l) => (l.trim() ? `${pad}${l}` : ""));
  // Its marker is never a line of the text
  let marker = doc.marker;
  while (lines.some((l) => l.trim() === marker)) {
    marker = `${marker}_`;
  }
  return `<<${doc.indented ? "-" : ""}${marker}\n${lines.join("\n")}\n${doc.end}${marker}`;
};

export const csvCell = (value) => (/[",\n\r]/.test(value) ? `"${value.replace(/"/g, '""')}"` : value);

/** The path of `source` read from a file at `from`, as a table's is. */
export const beside = (from, source) => {
  const dir = from.includes("/") ? from.slice(0, from.lastIndexOf("/") + 1) : "";
  return dir + source;
};

/** A key made from a name as a GM gives it, e.g. "Crypt Ghoul" is
 * `crypt_ghoul`, or `fallback` if it has no letters or digits. */
export const keyFrom = (name, fallback) => {
  const key = name.toLowerCase().replace(/[^a-z0-9]+/g, "_").replace(/^_+|_+$/g, "");
  return !key ? fallback : /^[0-9]/.test(key) ? `_${key}` : key;
};

/** A block of the graph, e.g. `procedure:apply_damage`, in words: "the
 * procedure Apply damage". */
export const nodeWords = (id) => {
  const at = id.indexOf(":");
  const kind = at < 0 ? "" : id.slice(0, at).replace(/_/g, " ");
  const name = (at < 0 ? id : id.slice(at + 1)).replace(/_/g, " ");
  const said = name.charAt(0).toUpperCase() + name.slice(1);
  return kind ? `the ${kind} ${said}` : said;
};

/** Which cell of a CSV line a column, from 1, is in. */
export const cellAt = (line, column) => {
  let cell = 0;
  let quoted = false;
  const chars = [...line];
  for (let i = 0; i < Math.min(column - 1, chars.length); i++) {
    const c = chars[i];
    if (c === '"') {
      quoted = !quoted;
    } else if (c === "," && !quoted) {
      cell += 1;
    }
  }
  return cell;
};
