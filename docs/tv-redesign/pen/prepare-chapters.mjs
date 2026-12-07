// Export the actual opening of each selected EPUB section using Wordperch's word offsets.
import { readFile } from "node:fs/promises";
import { readingWords } from "./local-library/reader-core.mjs";
const [file, selection] = process.argv.slice(2);
const book = JSON.parse(await readFile(file, "utf8"));
const { tokens } = readingWords(book.text);
const parts = selection ? JSON.parse(await readFile(selection, "utf8")) : [];
if (!selection) {
  let current;
  for (const section of book.sections.filter((s) => !s.frontMatter)) {
    if (
      /^(?:book|part|volume)\s+(?:[ivxlcdm]+|\d+|one|two|three|four|five|six|seven|eight|nine|ten)\b/i.test(
        section.title,
      )
    ) {
      current = { name: section.title, starts: [] };
      parts.push(current);
    } else if (
      /^chapter\s+(?:\d+|[ivxlcdm]+|one|two|three|four|five|six|seven|eight|nine|ten)\b/i.test(
        section.title,
      )
    ) {
      if (!current) {
        current = { name: book.title, starts: [] };
        parts.push(current);
      }
      current.starts.push(section.start);
    }
  }
}
const seen = new Set();
for (const part of parts) {
  if (!part.name?.trim() || !Array.isArray(part.starts))
    throw Error("Expected part name and section starts");
  part.chapters = part.starts.map((start) => {
    const i = book.sections.findIndex((s) => s.start === start);
    if (i < 0 || seen.has(start))
      throw Error("Unexpected or duplicate chapter boundary: " + start);
    seen.add(start);
    const end = book.sections[i + 1]?.start ?? tokens.length;
    // An author's epigraph can itself be a spoiler; the reviewer receives these lines separately in context.
    const excerpt = book.text.slice(
      tokens[start].start,
      tokens[Math.min(start + 420, end) - 1].end,
    );
    return { section: book.sections[i].title, start, excerpt };
  });
  delete part.starts;
}
if (!seen.size)
  throw Error(
    "This edition needs an explicit selection of chapter boundaries. See README.",
  );
process.stdout.write(
  JSON.stringify({
    edition: book.edition,
    parts: parts.filter((p) => p.chapters.length),
  }),
);
