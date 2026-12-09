// Assemble les PNG de assets/icon en un .ico multi-tailles (PNG compresse, Vista+).
// Usage : node tools/make-ico.mjs
import { readFileSync, writeFileSync, existsSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const dir = join(here, "..", "assets", "icon");
const sizes = [16, 24, 32, 48, 64, 128, 256];

const images = sizes.map((size) => {
  const file = join(dir, `${size}.png`);
  if (!existsSync(file)) throw new Error(`image manquante : ${file}`);
  return { size, data: readFileSync(file) };
});

const header = Buffer.alloc(6);
header.writeUInt16LE(0, 0); // reserve
header.writeUInt16LE(1, 2); // type icone
header.writeUInt16LE(images.length, 4);

let offset = 6 + images.length * 16;
const entries = [];
for (const { size, data } of images) {
  const entry = Buffer.alloc(16);
  entry.writeUInt8(size >= 256 ? 0 : size, 0); // largeur (0 = 256)
  entry.writeUInt8(size >= 256 ? 0 : size, 1); // hauteur
  entry.writeUInt8(0, 2); // couleurs de palette
  entry.writeUInt8(0, 3); // reserve
  entry.writeUInt16LE(1, 4); // plans
  entry.writeUInt16LE(32, 6); // bits par pixel
  entry.writeUInt32LE(data.length, 8);
  entry.writeUInt32LE(offset, 12);
  entries.push(entry);
  offset += data.length;
}

const out = join(dir, "..", "papier.ico");
writeFileSync(out, Buffer.concat([header, ...entries, ...images.map((i) => i.data)]));
console.log(`assets/papier.ico ecrit (${images.length} tailles)`);
