#!/usr/bin/env node
// Faux gh pour la démonstration et les tests : aucune requête, aucun compte. Il répond aux appels de
// l'agent avec des pull requests inventées et retient les avis et les fusions dans `~/.demo/gh.json`.
// Avec `~/.demo/gh-signed-out`, il n'est connecté à aucun compte jusqu'à `gh auth login`.
"use strict";
const fs = require("node:fs");
const path = require("node:path");
const readline = require("node:readline");

const args = process.argv.slice(2);
const demo = path.join(process.env.HOME, ".demo");
const signedOut = path.join(demo, "gh-signed-out");
const memory = path.join(demo, "gh.json");
const state = fs.existsSync(memory)
  ? JSON.parse(fs.readFileSync(memory, "utf8"))
  : {};
const save = () => {
  fs.mkdirSync(demo, { recursive: true });
  fs.writeFileSync(memory, JSON.stringify(state));
};
const field = (name) =>
  args
    .map((arg) => arg.match(/^--(?:raw-)?field=([^=]+)=([\s\S]*)$/))
    .find((found) => found?.[1] === name)?.[2];
const ago = (hours) => new Date(Date.now() - hours * 3_600_000).toISOString();
const refuse = (message, code = 1) => {
  console.error(message);
  process.exit(code);
};

const ME = "camille";
const oid = (number) => String(number).padStart(40, "a");
const check = (name, conclusion, isRequired = true) => ({
  name,
  status: conclusion ? "COMPLETED" : "IN_PROGRESS",
  conclusion,
  isRequired,
  detailsUrl: "https://github.com/exemple/atelier-velo/actions",
});
const review = (login, verdict, body, hours, number) => ({
  author: { login },
  state: verdict,
  body,
  submittedAt: ago(hours),
  commit: { oid: oid(number) },
});
const comment = (login, body, hours) => ({
  author: { login },
  body,
  createdAt: ago(hours),
});

const PULLS = [
  {
    number: 14,
    title: "Prévenir par SMS la veille du rendez-vous",
    author: "noa",
    branch: "rappel-sms",
    hours: 3,
    commits: 3,
    asked: true,
    decision: "REVIEW_REQUIRED",
    merge: "BLOCKED",
    requested: [ME],
    checks: [
      check("Tests", "SUCCESS"),
      check("Types", "SUCCESS"),
      check("Aperçu du site", "SUCCESS", false),
    ],
    body: `<!-- Merci de décrire votre changement -->
Un message part la veille à 18 h, seulement si le client a laissé son numéro.

- le texte tient en un seul SMS
- un rendez-vous déplacé annule l'ancien rappel
- \`RAPPEL_SMS=non\` coupe tous les envois

Reste à décider : faut-il aussi prévenir le matin même ?`,
    files: [
      [
        "src/rappel.ts",
        9,
        1,
        `@@ -1,4 +1,12 @@
 import { envoyer } from "./sms";
+import { veille } from "./dates";
 
-export const rappel = 14;
+export async function rappeler(rdv: RendezVous) {
+  if (!rdv.telephone || process.env.RAPPEL_SMS === "non") return;
+  await envoyer({
+    a: rdv.telephone,
+    le: veille(rdv.date, 18),
+    texte: \`Votre vélo est attendu demain à \${rdv.heure}.\`,
+  });
+}`,
      ],
      [
        "src/dates.ts",
        5,
        0,
        `@@ -0,0 +1,5 @@
+export function veille(date: Date, heure: number) {
+  const jour = new Date(date);
+  jour.setDate(jour.getDate() - 1);
+  return jour.setHours(heure, 0, 0, 0);
+}`,
      ],
    ],
    threads: [
      {
        isResolved: false,
        isOutdated: false,
        path: "src/dates.ts",
        line: 4,
        comments: {
          nodes: [
            comment(
              "sacha",
              "Et si le rendez-vous est un lundi ? Le rappel partirait un dimanche soir.",
              2,
            ),
            comment(
              "noa",
              "Bien vu. Je propose le samedi à 11 h dans ce cas.",
              1,
            ),
          ],
        },
      },
      {
        isResolved: true,
        isOutdated: true,
        path: "src/rappel.ts",
        line: null,
        comments: {
          nodes: [comment("sacha", "Il manque la virgule dans le message.", 5)],
        },
      },
    ],
    comments: [
      comment(
        "noa",
        "Testé avec trois numéros de l'atelier, tout est arrivé.",
        2,
      ),
    ],
  },
  {
    number: 12,
    title: "Choisir le vélo à réviser dans le formulaire",
    author: ME,
    branch: "reservation-en-ligne",
    hours: 6,
    commits: 4,
    decision: "CHANGES_REQUESTED",
    merge: "BLOCKED",
    checks: [
      check("Tests", "FAILURE"),
      check("Types", "SUCCESS"),
      check("Aperçu du site", null, false),
    ],
    body: "Le client indique son vélo avant de choisir un créneau.",
    files: [
      ["src/components/Velo.astro", 1, 0, "@@ -0,0 +1 @@\n+<select></select>"],
    ],
    reviews: [
      review(
        "sacha",
        "CHANGES_REQUESTED",
        "La liste est vide quand le client n'a pas encore de vélo enregistré.",
        4,
        12,
      ),
    ],
  },
  {
    number: 15,
    title: "Alléger les photos de l'atelier",
    author: "sacha",
    branch: "photos-legeres",
    hours: 20,
    commits: 1,
    decision: "APPROVED",
    merge: "CLEAN",
    checks: [check("Tests", "SUCCESS"), check("Types", "SUCCESS")],
    body: "Les photos passent en AVIF, avec les mêmes dimensions.",
    files: [["src/assets/atelier.avif", 0, 0, undefined]],
    reviews: [review("noa", "APPROVED", "", 18, 15)],
  },
  {
    number: 9,
    title: "Refonte de la page des tarifs",
    author: "noa",
    branch: "tarifs-2027",
    hours: 70,
    commits: 7,
    draft: true,
    merge: "DRAFT",
    checks: [],
    body: "",
    files: [
      [
        "src/pages/tarifs.astro",
        41,
        18,
        "@@ -1 +1 @@\n-<h1>Tarifs</h1>\n+<h1>Combien coûte une révision</h1>",
      ],
    ],
  },
];

// Tickets inventés. `~/.demo/issues.json` les remplace : les parcours y mettent des cas pénibles.
const custom = path.join(demo, "issues.json");
const ISSUES = fs.existsSync(custom)
  ? JSON.parse(fs.readFileSync(custom, "utf8"))
  : [
      {
        number: 21,
        title: "Le créneau du samedi reste proposé quand l'atelier est fermé",
        author: "noa",
        assignees: [ME],
        labels: ["anomalie", "réservation"],
        hours: 5,
        body: "Les jours fériés, le formulaire propose encore 9h à 12h.\n\n1. ouvrir la page de réservation\n2. choisir le 1er mai\n\nUn créneau apparaît alors que l'atelier est fermé.",
        comments: [
          comment("sacha", "Vu aussi le 8 mai, avec deux réservations.", 3),
        ],
      },
      {
        number: 18,
        title: "Afficher le prix d'une révision avant de réserver",
        author: "sacha",
        labels: ["amélioration"],
        hours: 30,
        body: "Les clients appellent pour connaître le prix.",
        pulls: [14],
      },
    ];

function ticket(issue) {
  return {
    number: issue.number,
    title: issue.title,
    url: `https://github.com/exemple/atelier-velo/issues/${issue.number}`,
    createdAt: ago(issue.hours + 26),
    updatedAt: ago(issue.hours),
    author: { login: issue.author },
    assignees: { nodes: (issue.assignees ?? []).map((login) => ({ login })) },
    labels: {
      nodes: (issue.labels ?? []).map((name) => ({ name, color: "46627f" })),
    },
    comments: { totalCount: (issue.comments ?? []).length },
    closedByPullRequestsReferences: {
      nodes: (issue.pulls ?? []).map((number) => ({ number, state: "OPEN" })),
    },
  };
}

function node(pull) {
  const { merged, opinion } = state[pull.number] ?? {};
  const mine =
    opinion && review(ME, opinion.state, opinion.body, 0, pull.number);
  const reviews = [...(pull.reviews ?? []), ...(mine ? [mine] : [])];
  const results = pull.checks.map(({ conclusion }) => conclusion);
  const rollup = results.includes("FAILURE")
    ? "FAILURE"
    : results.includes(null)
      ? "PENDING"
      : "SUCCESS";
  const agreed = mine?.state === "APPROVED";
  const files = pull.files;
  return {
    id: `PR_${pull.number}`,
    number: pull.number,
    title: pull.title,
    url: `https://github.com/exemple/atelier-velo/pull/${pull.number}`,
    state: merged ? "MERGED" : "OPEN",
    isDraft: Boolean(pull.draft),
    createdAt: ago(pull.hours + 26),
    updatedAt: ago(pull.hours),
    viewerDidAuthor: pull.author === ME,
    author: { login: pull.author },
    headRefName: pull.branch,
    baseRefName: "main",
    headRefOid: oid(pull.number),
    additions: files.reduce((sum, file) => sum + file[1], 0),
    deletions: files.reduce((sum, file) => sum + file[2], 0),
    changedFiles: files.length,
    totalCommentsCount: (pull.comments ?? []).length,
    reviewDecision: agreed ? "APPROVED" : (pull.decision ?? null),
    mergeable: "MERGEABLE",
    mergeStateStatus: agreed && pull.merge === "BLOCKED" ? "CLEAN" : pull.merge,
    body: pull.body,
    isInMergeQueue: false,
    autoMergeRequest: null,
    viewerLatestReview: mine ?? null,
    commits: {
      totalCount: pull.commits,
      nodes: [
        {
          commit: {
            statusCheckRollup: pull.checks.length
              ? {
                  state: rollup,
                  contexts: {
                    totalCount: pull.checks.length,
                    nodes: pull.checks,
                  },
                }
              : null,
          },
        },
      ],
    },
    reviewRequests: {
      nodes: mine
        ? []
        : (pull.requested ?? []).map((login) => ({
            requestedReviewer: { login },
          })),
    },
    latestOpinionatedReviews: {
      nodes: reviews.filter(({ state }) => state !== "COMMENTED"),
    },
    reviews: { totalCount: reviews.length, nodes: reviews },
    comments: {
      totalCount: (pull.comments ?? []).length,
      nodes: pull.comments ?? [],
    },
    reviewThreads: {
      totalCount: (pull.threads ?? []).length,
      nodes: pull.threads ?? [],
    },
  };
}

const waiting = () => ({
  nodes: PULLS.filter(
    ({ number, asked }) => asked && !state[number]?.opinion,
  ).map(({ number }) => ({
    id: `PR_${number}`,
  })),
});
const find = (number) =>
  PULLS.find((pull) => pull.number === Number(number)) ??
  refuse("gh: Not Found (HTTP 404)");

async function login() {
  const lines = readline.createInterface({
    input: process.stdin,
    output: process.stdout,
  });
  const ask = (question) =>
    new Promise((done) => lines.question(question, done));
  await ask(
    "? How would you like to proceed? Set up gh as your Git credential helper (recommended) ",
  );
  await ask(
    "! First copy your one-time code: DEMO-0000\nPress Enter to open https://github.com/login/device in your browser... ",
  );
  fs.rmSync(signedOut, { force: true });
  console.log("✓ Authentication complete.");
  lines.close();
}

const [command, action] = args;
const route = args.find((arg) => arg.startsWith("repos/")) ?? "";
const number = route.match(/pulls\/(\d+)/)?.[1];
const print = (value) => process.stdout.write(JSON.stringify(value));

if (command === "auth" && action === "login") void login();
else if (command === "--version")
  console.log("gh version 2.108.0 (2026-12-16)");
else if (fs.existsSync(signedOut))
  refuse("To get started with GitHub CLI, please run:  gh auth login", 4);
else if (command === "api" && action === "graphql") {
  const viewer = { login: ME };
  const query = field("query") ?? "";
  if (query.includes("issue(number:")) {
    const issue = ISSUES.find((one) => one.number === Number(field("number")));
    print({
      data: {
        viewer,
        repository: {
          issue: issue
            ? {
                ...ticket(issue),
                state: "OPEN",
                body: issue.body ?? "",
                comments: {
                  totalCount: (issue.comments ?? []).length,
                  nodes: issue.comments ?? [],
                },
              }
            : null,
        },
      },
    });
  } else if (query.includes("fragment ticket on Issue")) {
    print({
      data: {
        viewer,
        r0: {
          hasIssuesEnabled: true,
          issues: { totalCount: ISSUES.length, nodes: ISSUES.map(ticket) },
        },
      },
    });
  } else if (field("number")) {
    print({
      data: {
        viewer,
        asked: waiting(),
        repository: {
          viewerPermission: "WRITE",
          mergeCommitAllowed: true,
          squashMergeAllowed: true,
          rebaseMergeAllowed: false,
          viewerDefaultMergeMethod: "SQUASH",
          pullRequest: node(find(field("number"))),
        },
      },
    });
  } else {
    const nodes = PULLS.filter(({ number }) => !state[number]?.merged).map(
      node,
    );
    print({
      data: {
        viewer,
        asked: waiting(),
        r0: { pullRequests: { totalCount: nodes.length, nodes } },
      },
    });
  }
} else if (command === "api" && route.includes("/files")) {
  print(
    find(number).files.map(([filename, additions, deletions, patch]) => ({
      filename,
      additions,
      deletions,
      patch,
    })),
  );
} else if (command === "api" && route.endsWith("/reviews")) {
  const states = {
    APPROVE: "APPROVED",
    REQUEST_CHANGES: "CHANGES_REQUESTED",
    COMMENT: "COMMENTED",
  };
  state[number] = {
    ...state[number],
    opinion: { state: states[field("event")], body: field("body") },
  };
  save();
  print({ id: 1 });
} else if (command === "pr" && action === "merge") {
  const pull = find(args[2]);
  if (node(pull).mergeStateStatus !== "CLEAN")
    refuse(
      `X Pull request exemple/atelier-velo#${pull.number} is not mergeable: the base branch policy prohibits the merge.`,
    );
  state[pull.number] = { ...state[pull.number], merged: true };
  save();
} else refuse(`faux gh : ${args.join(" ")} n'est pas prévu`);
