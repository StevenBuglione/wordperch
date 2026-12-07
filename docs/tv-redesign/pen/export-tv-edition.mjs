// Export private editions, shared word positions and independently gated image files.
import {
  readFile,
  writeFile,
  mkdir,
  copyFile,
  rename,
  mkdtemp,
  rm,
  readdir,
} from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { readingWords, focusParts } from "./local-library/reader-core.mjs";
const base = fileURLToPath(new URL("./local-library/", import.meta.url));
const [destination, ...ids] = process.argv.slice(2);
if (!destination || !ids.length)
  throw Error("Usage: node export-tv-edition.mjs OUTPUT BOOK_ID ...");
const read = async (file) => JSON.parse(await readFile(file, "utf8"));
for (const id of ids) {
  if (!/^\d+$/.test(id)) throw Error("Expected a numeric catalogue ID");
  const book = await read(path.join(base, "editions", id + ".json"));
  const metadata = await read(
    path.join(base, "reader-cache", id + ".meta.json"),
  );
  if (!/^[a-f0-9]{64}$/.test(book.edition) || book.edition !== metadata.edition)
    throw Error("Edition mismatch");
  const parent = path.resolve(destination, id);
  await mkdir(parent, { recursive: true });
  const folder = path.join(parent, book.edition);
  await mkdir(folder, { recursive: true });
  const temp = await mkdtemp(path.join(parent, ".prepare-"));
  try {
    let guide;
    try {
      guide = await read(
        path.join(base, "reader-cache", id + ".chapters.json"),
      );
    } catch (e) {
      if (e.code !== "ENOENT") throw e;
    }
    const cards = new Map(
      (guide?.edition === book.edition ? guide.parts : []).flatMap((p) =>
        p.chapters.map((c) => [c.start, { ...c, part: p.name }]),
      ),
    );
    const art = {};
    const people = [];
    let hero = "";
    let backdrop = "";
    async function copy(name, reveal) {
      if (!name || !Number.isSafeInteger(reveal) || reveal < 0) return "";
      if (!/^[A-Za-z0-9_-]{1,120}$/.test(name))
        throw Error("Invalid artwork name");
      await copyFile(
        path.join(base, "assets", name + ".webp"),
        path.join(temp, name + ".webp"),
      );
      art[name] = Math.max(art[name] ?? 0, reveal);
      return name;
    }
    const peopleMeta = metadata.art?.people || [];
    for (const p of peopleMeta) {
      const image = await copy(p.image, p.revealAt);
      if (image)
        people.push({
          id: p.id,
          name: p.name,
          role: p.role,
          bio: p.bio,
          image,
          evidence: p.evidence,
        });
    }
    const h = metadata.art?.hero;
    if (h) {
      backdrop = await copy(h.asset, h.revealAt);
      const person = peopleMeta.find((p) => p.id === h.featurePerson);
      hero =
        person && h.featureAsset
          ? await copy(h.featureAsset, Math.max(person.revealAt, h.revealAt))
          : await copy(h.asset, h.revealAt);
    }
    const { tokens } = readingWords(book.text);
    const sections = [];
    let spineIndex = 0;
    for (const [i, s] of book.sections.entries()) {
      const end = book.sections[i + 1]?.start ?? tokens.length;
      const card = cards.get(s.start);
      const item = {
        start: s.start,
        end,
        spine: s.spineIndex,
        label: s.title,
        frontMatter: s.frontMatter,
        title: card?.title || s.title,
        part: card?.part || "",
        teaser: card?.teaser || "",
        image: card ? await copy(card.asset, 0) : "",
      };
      sections.push(item);
      const words = tokens.slice(s.start, end).map((t) => {
        while (book.spines?.[spineIndex + 1]?.startIndex <= t.legacyIndex)
          spineIndex++;
        return [
          ...focusParts(t.text),
          t.legacyIndex,
          t.start,
          book.spines?.[spineIndex]?.spineIndex ?? 0,
        ];
      });
      const blockSize = 2048;
      item.blocks = [];
      for (let at = 0; at < words.length; at += blockSize) {
        const first = words[at];
        const start = s.start + at;
        item.blocks.push({ start, offset: first[4], legacy: first[3] });
        await writeFile(
          path.join(temp, start + ".json"),
          JSON.stringify(words.slice(at, at + blockSize)),
        );
      }
    }
    const manifest = {
      edition: book.edition,
      title: book.title,
      count: tokens.length,
      sections,
      people,
      hero,
      backdrop,
      art,
    };
    await writeFile(path.join(temp, "index.json"), JSON.stringify(manifest));
    for (const f of await readdir(temp))
      if (f !== "index.json")
        await rename(path.join(temp, f), path.join(folder, f));
    await rename(
      path.join(temp, "index.json"),
      path.join(folder, "index.json"),
    );
    console.log(
      id,
      sections.length,
      "sections,",
      Object.keys(art).length,
      "images",
    );
  } finally {
    await rm(temp, { recursive: true, force: true });
  }
}
