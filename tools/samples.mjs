// Génère des PDF de test (N pages, texte centré), sans dépendance.
// Usage : node tools/samples.mjs dossier-de-sortie
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

function pdf(pageCount, title) {
  const objects = []; // objects[1] = object 1 ...
  const pageIds = [];
  const contentIds = [];
  for (let i = 0; i < pageCount; i++) {
    pageIds.push(4 + i * 2);
    contentIds.push(5 + i * 2);
  }
  objects[1] = "<< /Type /Catalog /Pages 2 0 R >>";
  objects[2] =
    `<< /Type /Pages /Count ${pageCount} /Kids [${pageIds.map((id) => `${id} 0 R`).join(" ")}] >>`;
  objects[3] = "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>";
  for (let i = 0; i < pageCount; i++) {
    const pageId = pageIds[i];
    const contentId = contentIds[i];
    objects[pageId] =
      `<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] ` +
      `/Resources << /Font << /F1 3 0 R >> >> /Contents ${contentId} 0 R >>`;
    const text = `BT /F1 36 Tf 90 700 Td (${title}) Tj ET BT /F1 18 Tf 90 640 Td (page ${i + 1} / ${pageCount}) Tj ET`;
    objects[contentId] = `<< /Length ${Buffer.byteLength(text, "latin1")} >>\nstream\n${text}\nendstream`;
  }

  let out = "%PDF-1.4\n";
  const offsets = [];
  for (let id = 1; id < objects.length; id++) {
    if (!objects[id]) continue;
    offsets[id] = Buffer.byteLength(out, "latin1");
    out += `${id} 0 obj\n${objects[id]}\nendobj\n`;
  }
  const xrefAt = Buffer.byteLength(out, "latin1");
  const count = objects.length; // ids 1..count-1
  out += `xref\n0 ${count}\n0000000000 65535 f \n`;
  for (let id = 1; id < count; id++) {
    const off = offsets[id] ?? 0;
    out += `${String(off).padStart(10, "0")} 00000 n \n`;
  }
  out += `trailer\n<< /Size ${count} /Root 1 0 R >>\nstartxref\n${xrefAt}\n%%EOF\n`;
  return Buffer.from(out, "latin1");
}

const dir = process.argv[2] ?? ".";
mkdirSync(dir, { recursive: true });
const files = [
  ["alpha-3p.pdf", 3, "Alpha"],
  ["beta-2p.pdf", 2, "Beta"],
  ["gamma-5p.pdf", 5, "Gamma"],
  ["test-1-2p.pdf", 2, "FICHIER 1"],
  ["test-2-3p.pdf", 3, "FICHIER 2"],
];
for (const [name, pages, title] of files) {
  writeFileSync(join(dir, name), pdf(pages, title));
  console.log(`${name} : ${pages} pages`);
}
