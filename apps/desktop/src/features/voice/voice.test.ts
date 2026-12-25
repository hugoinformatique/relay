import { expect, test } from "vitest";
import { insert } from "./dictation";
import { base64, wav } from "./recorder";

test("un texte dicté se place au curseur, avec les espaces qui manquent", () => {
  expect(insert("", 0, " Bonjour. ")).toEqual(["Bonjour.", 8]);
  expect(insert("Corrige", 7, "le formulaire")).toEqual(["Corrige le formulaire", 21]);
  expect(insert("Corrige vite", 7, "tout")).toEqual(["Corrige tout vite", 12]);
  expect(insert("Corrige, vite", 7, "tout")).toEqual(["Corrige tout, vite", 12]);
  expect(insert("Titre\nsuite", 6, "ma")).toEqual(["Titre\nma suite", 9]);
});

test("l'enregistrement est un WAV mono, 16 bits, 16 kHz", () => {
  const file = wav(new Float32Array([0, 1, -1, 2]));
  const view = new DataView(file.buffer);
  expect(new TextDecoder().decode(file.slice(0, 4))).toBe("RIFF");
  expect(view.getUint32(4, true)).toBe(file.length - 8);
  expect([view.getUint16(22, true), view.getUint32(24, true), view.getUint16(34, true)]).toEqual([
    1, 16_000, 16,
  ]);
  expect([0, 1, 2, 3].map((at) => view.getInt16(44 + at * 2, true))).toEqual([
    0, 32767, -32767, 32767,
  ]);
  expect(base64(new Uint8Array(70_000)).length).toBe(93_336);
});
