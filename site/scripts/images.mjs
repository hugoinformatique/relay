// Découpe les captures de l'app pour le site : node scripts/images.mjs <dossier des captures>
// Les captures viennent de apps/desktop/tests/site.spec.ts (données fictives).
import sharp from "sharp";

const from = process.argv[2];
if (!from) throw new Error("dossier des captures attendu");

/** Zones en points de l'app, `scale` étant la densité de la capture. Fenêtre de 1180 × 740, ou 650 × 700 pour les vues « etroit ». */
const cuts = [
  { name: "soir", source: "soir", scale: 2 },
  { name: "matin", source: "chat-light", scale: 2 },
  { name: "terminal", source: "terminal-light", scale: 2 },
  { name: "soir-mobile", source: "etroit-soir", scale: 3, area: [226, 432, 420, 263] },
  { name: "matin-mobile", source: "etroit-chat", scale: 3, area: [226, 180, 420, 263] },
  { name: "chat-mobile", source: "etroit-chat", scale: 3, area: [226, 68, 420, 626] },
  { name: "terminal-mobile", source: "etroit-terminal", scale: 3, area: [226, 50, 420, 626] },
  { name: "question", source: "question-dark", scale: 4, area: [284, 453, 576, 273] },
  { name: "question-mobile", source: "etroit-question", scale: 3, area: [238, 414, 398, 272] },
  { name: "sous-agents", source: "detail-dark", scale: 4, area: [0, 120, 270, 245] },
  { name: "branches", source: "detail-dark", scale: 4, area: [884, 256, 296, 444] },
  { name: "limites", source: "consommation-light", scale: 2, area: [331, 164, 787, 291] },
  { name: "limites-mobile", source: "etroit-consommation", scale: 3, area: [246, 160, 382, 306] },
];

for (const { name, source, scale, area } of cuts) {
  const image = sharp(`${from}/${source}.png`);
  if (area) {
    const [left, top, width, height] = area.map((value) => value * scale);
    image.extract({ left, top, width, height });
  }
  await image.png({ compressionLevel: 9 }).toFile(`src/images/${name}.png`);
}
