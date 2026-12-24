import assert from "node:assert/strict";
import { test } from "node:test";
import { questions } from "../questions.ts";
import { finder, near, tokens } from "./ask.ts";

const find = finder(questions);
const best = (text: string) =>
  questions[find(text)[0]?.index ?? -1]?.question.replace(/\u00a0/g, " ");

test("chaque question écrite se retrouve elle-même", () => {
  for (const { question } of questions)
    assert.equal(best(question), question.replace(/\u00a0/g, " "));
});

test("des questions posées autrement mènent à la bonne réponse", () => {
  const asked: Record<string, string> = {
    "c'est combien ?": "Relay est-il gratuit ?",
    "ça coûte cher ?": "Relay est-il gratuit ?",
    "quel est le prix": "Relay est-il gratuit ?",
    "est-ce open source ?": "Relay est-il gratuit ?",
    "si j'éteins mon mac la nuit ça continue ?": "Que se passe-t-il quand je ferme le Mac ?",
    "je coupe le wifi": "Que se passe-t-il quand je ferme le Mac ?",
    "ça marche sur iphone ?": "Quand arrivent Windows et l’iPhone ?",
    "version windows": "Quand arrivent Windows et l’iPhone ?",
    "vous avez une app android ?": "Quand arrivent Windows et l’iPhone ?",
    "combien de ram pour le serveur": "Quel serveur choisir ?",
    "quel vps louer": "Quel serveur choisir ?",
    "un hébergeur à conseiller ?": "Quel serveur choisir ?",
    "mac mini": "Un Mac mini peut-il servir de serveur ?",
    "est-ce que ça marche avec gemini": "Quels outils IA fonctionnent ?",
    "claude code": "Quels outils IA fonctionnent ?",
    "j'ai atteint mon quota": "Que faire quand un compte atteint sa limite ?",
    "plusieurs comptes claude": "Que faire quand un compte atteint sa limite ?",
    "vous stockez mon mdp ?": "Mon mot de passe est-il enregistré ?",
    "mot de passe": "Mon mot de passe est-il enregistré ?",
    "mes données sont-elles privées ?": "Par où passe mon code ?",
    "il faut un vpn ?": "Faut-il installer Tailscale ?",
    tailscal: "Faut-il installer Tailscale ?",
    "on m'a volé mon ordinateur": "Et si je perds mon Mac ?",
    "comment désinstaller": "Comment retirer Relay d’un serveur ?",
    "supprimer relay": "Comment retirer Relay d’un serveur ?",
    "firewall et docker": "Le pare-feu protège-t-il aussi Docker ?",
    "macos dit que l'app est endommagée": "Pourquoi macOS bloque la première ouverture ?",
    "c'est stable ?": "Qu’est-ce qui reste à vérifier ?",
    "le serveur a planté": "Et si le serveur redémarre ?",
  };
  for (const [text, question] of Object.entries(asked)) assert.equal(best(text), question, text);
});

test("une question sans rapport ne reçoit pas de réponse inventée", () => {
  for (const text of [
    "",
    "?",
    "bonjour",
    "quelle heure est-il",
    "recette de crêpes",
    "asdfgh",
    "qui a gagné le match",
  ]) {
    assert.deepEqual(find(text), [], text);
  }
});

test("les fautes d'une lettre passent, pas les mots différents", () => {
  assert.ok(near("serveur", "sereur") && near("docker", "dokcer") && near("limite", "limote"));
  assert.ok(!near("docker", "dollar") && !near("mac", "macos"));
  assert.deepEqual(tokens("Où sont mes Données ?"), ["donnee"]);
});
