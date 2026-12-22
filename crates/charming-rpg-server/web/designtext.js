// A design's text, read and changed by the workshop's module (see The
// workshop in PAGE.md): what its tabs share, each of which writes its own
// blocks. `ctx` is the workshop's, for the design's files and its module.

/** The paths of the design's HCL files, in order. */
export const hclFiles = (ctx) => Object.keys(ctx.files()).filter((p) => p.endsWith(".charmrpg")).sort();

/** The structure of a file of the design, or of `text` in its place; `null`
 * without the module. */
export const structureOf = (ctx, path, text) =>
  ctx.call("structure", { path, text: text ?? ctx.files()[path] })?.structure ?? null;

/** As `structureOf`, its top-level blocks and attributes alone. */
export const elementsOf = (ctx, path, text) => structureOf(ctx, path, text)?.elements ?? [];

/** `text`, the file at `path`, after one edit made by the module, not kept,
 * or an error saying why not: `without` where there is no module. */
export function editedText(ctx, path, edit, text, without) {
  const answer = ctx.call("edit", { path, text, edit });
  if (!answer) {
    throw new Error(without);
  }
  if (answer.error) {
    throw new Error(answer.error);
  }
  return answer.text;
}

/** Each top-level block of the design's HCL files with this ident. */
export function blocksOf(ctx, ident) {
  return hclFiles(ctx).flatMap((path) =>
    elementsOf(ctx, path)
      .map((block, index) => ({ path, index, block }))
      .filter(({ block }) => block.kind === "block" && block.ident === ident));
}
