// Découpe les captures de l'app pour le site : node scripts/images.mjs <dossier des captures>
// Les captures viennent de apps/desktop/tests/site.spec.ts (données fictives).
import sharp from "sharp";

const from = process.argv[2];
if (!from) throw new Error("dossier des captures attendu");

/** Zones en points de l'app, `scale` étant la densité de la capture : fenêtre entière, ou conversation seule pour les téléphones. */
const phone = [226, 0, 424, 700];
const cuts = [
  { name: "jour", source: "jour", scale: 2 },
  { name: "nuit", source: "nuit", scale: 2 },
  { name: "jour-mobile", source: "etroit-jour", scale: 3, area: phone },
  { name: "nuit-mobile", source: "etroit-nuit", scale: 3, area: phone },
];

for (const { name, source, scale, area } of cuts) {
  const image = sharp(`${from}/${source}.png`);
  if (area) {
    const [left, top, width, height] = area.map((value) => value * scale);
    image.extract({ left, top, width, height });
  }
  await image.png({ compressionLevel: 9 }).toFile(`src/images/${name}.png`);
}
