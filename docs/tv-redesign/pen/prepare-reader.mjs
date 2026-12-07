// Prepare private reader data with the same EPUB, word and focus implementation as the G2.
import { build } from "esbuild";
import { readFile, writeFile, mkdir, rename } from "node:fs/promises";
import { createHash } from "node:crypto";
import { fileURLToPath, pathToFileURL } from "node:url";
import path from "node:path";

const here = path.dirname(fileURLToPath(import.meta.url));
const out = path.join(here, "local-library");
await mkdir(path.join(out, "editions"), { recursive: true });
await mkdir(path.join(out, "reader-cache"), { recursive: true });
const core = path.join(out, "reader-core.mjs");
await build({
  stdin: {
    contents:
      'export {parseEpub} from "./epub"; export {readingWords,readingIndex} from "./words"; export {focusParts} from "./focus";',
    resolveDir: path.resolve(here, "../../../src"),
  },
  bundle: true,
  format: "esm",
  platform: "browser",
  target: "es2022",
  outfile: core,
  minify: true,
  legalComments: "inline",
});
if (!process.argv[2]) process.exit(0);
const { parseEpub, readingWords, readingIndex } = await import(
  pathToFileURL(core).href
);
const specs = JSON.parse(await readFile(process.argv[2], "utf8"));
for (const { id, edition, file, resume } of specs) {
  if (!/^\d+$/.test(id)) throw Error("Invalid edition id");
  const bytes = await readFile(file);
  const digest = edition || createHash("sha256").update(bytes).digest("hex");
  const parsed = parseEpub(bytes);
  const tokenized = readingWords(parsed.text);
  if (!tokenized.tokens.length)
    throw Error("The edition has no readable words");
  const sections = parsed.sections
    .filter((s) => s.wordCount > 0)
    .map((s) => ({
      title: s.title,
      spineIndex: parsed.spines.findLast(
        (spine) => spine.startIndex <= s.startIndex,
      )?.spineIndex,
      start: readingIndex(tokenized, { index: s.startIndex }),
      frontMatter: s.frontMatter,
    }))
    .filter((s, i, a) => !i || s.start > a[i - 1].start);
  const matched = resume?.edition === digest;
  const info = {
    id,
    edition: digest,
    title: parsed.title,
    sections,
    spines: parsed.spines,
    wordCount: tokenized.tokens.length,
    index: matched
      ? readingIndex(tokenized, resume)
      : sections.find((s) => !s.frontMatter)?.start || 0,
    wpm: matched ? resume.wpm : 300,
    hasBookmark: matched,
  };
  info.word = tokenized.tokens[info.index].text;
  const base = path.join(out, "editions", id);
  // Store the canonical text once. Tokenize on opening a title, never on every tick.
  await writeFile(
    base + ".json.tmp",
    JSON.stringify({ ...info, text: parsed.text }),
  );
  await rename(base + ".json.tmp", base + ".json");
  const record = { ...info };
  // A prepared illustration becomes available only when all of its supporting text is behind the bookmark.
  try {
    const pack = JSON.parse(
      await readFile(path.join(out, "reader-cache", id + ".art.json"), "utf8"),
    );
    if (pack.edition === digest) {
      const section = sections.find((s) => s.title === pack.chapter);
      if (section) {
        const first = tokenized.tokens[section.start].start;
        const next = sections[sections.indexOf(section) + 1];
        const stop = next
          ? tokenized.tokens[next.start].start
          : parsed.text.length;
        const excerpt = parsed.text.slice(first, stop);
        const validate = (item) => {
          if (!item?.evidence?.length) return null;
          const ends = item.evidence.map((phrase) => {
            const at = excerpt.indexOf(phrase);
            return at < 0 ? -1 : first + at + phrase.length;
          });
          if (ends.includes(-1)) return null;
          return { ...item, revealAt: Math.max(...ends) };
        };
        record.art = {
          ...pack,
          hero: validate(pack.hero),
          people: pack.people.map(validate).filter(Boolean),
        };
      }
    }
  } catch (error) {
    if (error.code !== "ENOENT") throw error;
  }
  await writeFile(
    path.join(out, "reader-cache", id + ".meta.json"),
    JSON.stringify(record),
  );
}
