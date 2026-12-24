/**
 * Retrouve, dans la page, la réponse écrite qui correspond à une question tapée.
 * Ce n'est pas une IA : des mots comparés à d'autres mots, sans rien envoyer.
 */
export interface Entry {
  question: string;
  answer: string;
  words: string;
}

const EMPTY = new Set(
  (
    "a ai alors as au aussi aux avec bien ca ce cela ces cet cette comme comment dans de des dois doit donc du elle en est et " +
    "etre eu fait faire faut il ils j je l la le les leur lui ma mais me mes moi mon n ne nos notre nous on ou par pas peut " +
    "peux plus pour pourquoi qu quand que quel quelle quelles quels qui quoi relay s sa sans se ses si son sont sur t te tes " +
    "toi ton tout tu un une utiliser va vos votre vous y app appli application avoir passe possible sert servir"
  ).split(" "),
);

/** Minuscules, sans accents, sans mots vides ni pluriels. */
export function tokens(text: string) {
  return text
    .toLowerCase()
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .split(/[^a-z0-9]+/)
    .filter((word) => word.length > 1 && !EMPTY.has(word))
    .map((word) => (word.length > 3 ? word.replace(/[sx]$/, "") : word));
}

/** Une lettre de trop, manquante, remplacée ou échangée avec sa voisine. La première est presque toujours juste. */
export function near(a: string, b: string) {
  if (a[0] !== b[0] || Math.abs(a.length - b.length) > 1) return false;
  let start = 0;
  while (start < a.length && a[start] === b[start]) start++;
  let end = 0;
  while (end < Math.min(a.length, b.length) - start && a.at(-1 - end) === b.at(-1 - end)) end++;
  const left = a.slice(start, a.length - end);
  const right = b.slice(start, b.length - end);
  return (
    Math.max(left.length, right.length) < 2 ||
    (left.length === 2 && left === [...right].reverse().join(""))
  );
}

/** De 0 à 1 : le même mot, le même début, ou une faute de frappe. */
function likeness(typed: string, known: string) {
  if (typed === known) return 1;
  const short = Math.min(typed.length, known.length);
  if (short >= 4 && (known.startsWith(typed) || typed.startsWith(known))) return 0.85;
  if (short >= 6 && known.slice(0, 5) === typed.slice(0, 5)) return 0.7;
  return short >= 5 && near(typed, known) ? 0.75 : 0;
}

export function finder(entries: readonly Entry[]) {
  const fields = entries.map(({ question, answer, words }) => [
    { list: tokens(question), weight: 1 },
    { list: tokens(words), weight: 0.9 },
    { list: tokens(answer), weight: 0.3 },
  ]);
  /** Un mot présent partout ne distingue rien. */
  const rare = (word: string) => {
    const spread = fields.filter((parts) =>
      parts.some(({ list }) => list.some((known) => likeness(word, known) > 0.7)),
    );
    return 1 / Math.sqrt(Math.max(1, spread.length));
  };

  /** Les entrées qui répondent à `text`, de la plus proche à la plus lointaine. */
  return (text: string) => {
    const typed = [...new Set(tokens(text))].map((word) => ({ word, value: rare(word) }));
    return fields
      .map((parts, index) => ({
        index,
        score: typed.reduce(
          (sum, { word, value }) =>
            sum +
            value *
              Math.max(
                0,
                ...parts.map(
                  ({ list, weight }) =>
                    weight * Math.max(0, ...list.map((known) => likeness(word, known))),
                ),
              ),
          0,
        ),
      }))
      .filter(({ score }) => score >= 0.24)
      .sort((a, b) => b.score - a.score || a.index - b.index);
  };
}
