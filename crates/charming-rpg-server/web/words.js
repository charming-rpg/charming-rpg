// Words the page says to people, which more than one part of it says. The
// engine's `words.rs` says the same, for what it writes in the Log.

/** A name's possessive: "Ovin Sallow's", but "Temple guards'", as a name
 * ending in `s` takes the apostrophe alone. */
export function possessive(name) {
  const text = String(name);
  return /s$/i.test(text) ? `${text}'` : `${text}'s`;
}

/** Words joined as a list is said: "A", "A and B", "A, B and C". */
export const listWords = (words) => words.length > 1 ? `${words.slice(0, -1).join(", ")} and ${words[words.length - 1]}` : words.join("");
