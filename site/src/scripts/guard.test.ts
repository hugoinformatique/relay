import assert from "node:assert/strict";
import { test } from "node:test";
import { DELAY, guard, TRIES, type Rules } from "./guard.ts";

const none: Rules = { key: false, wall: false, ban: false, fresh: false };
const all: Rules = { key: true, wall: true, ban: true, fresh: true };
const halves = [16, 32, 32, 20, 32, 24, 32];
const make = (rules: Rules, count = 7, width = 420, height = 270) => {
  const life = guard(count);
  Object.assign(life.rules, rules);
  life.fit(width, height, halves);
  life.rest();
  return life;
};
const run = (life: ReturnType<typeof guard>, seconds: number, each = () => {}) => {
  for (let frame = 0; frame < seconds * 60; frame++) {
    life.flow(1 / 60);
    each();
  }
};
/** La distance entre le centre du serveur et le point le plus proche de la goutte. */
const near = ({ x, y, half }: { x: number; y: number; half: number }) =>
  Math.hypot(Math.max(Math.abs(x) - half, 0), y);

for (const [name, count, width, height] of [
  ["ordinateur", 7, 420, 270],
  ["téléphone", 5, 179, 175],
] as const) {
  test(`protégé, rien n'atteint le serveur (${name})`, () => {
    const life = make(all, count, width, height);
    let closest = Infinity;
    run(life, 60, () => {
      for (const robot of life.robots) {
        assert.notEqual(robot.mode, "in");
        if (robot.size > 0.5) closest = Math.min(closest, near(robot));
      }
    });
    const [skin] = life.look().ring;
    assert.ok(closest > skin - 20, `à ${closest.toFixed(0)} pour une peau à ${skin.toFixed(0)}`);
  });

  test(`sans réglage, les robots s'accrochent ; chaque réglage renvoie les siens (${name})`, () => {
    const life = make(none, count, width, height);
    const stuck = (kind: string) =>
      life.robots.filter((robot) => robot.kind === kind && robot.mode === "in").length;
    run(life, 6);
    assert.ok(stuck("password") > 0 && stuck("port") > 0);
    life.rules.key = true;
    run(life, 2);
    assert.equal(stuck("password"), 0);
    assert.ok(stuck("port") > 0);
    life.rules.wall = true;
    run(life, 2);
    assert.equal(stuck("port"), 0);
    const [skin] = life.look().ring;
    assert.ok(life.robots.every((robot) => robot.size < 0.5 || near(robot) > skin - 20));
  });

  test(`les gouttes restent dans le cadre (${name})`, () => {
    let frames = 0;
    for (const rules of [all, none, { ...all, key: false }, { ...all, ban: false }]) {
      const life = make(rules, count, width, height);
      run(life, 40, () => {
        // Les réglages changent en cours de route : c'est là que les gouttes sont projetées.
        if (!(++frames % 500)) Object.assign(life.rules, frames % 1000 ? none : rules);
        for (const robot of life.robots) {
          if (robot.mode === "out" || robot.size < 0.5) continue;
          const round = width < 240 ? 13 : 15;
          assert.ok(Math.abs(robot.x) + robot.half + round < width, `x ${robot.x}`);
          assert.ok(Math.abs(robot.y) + round < height, `y ${robot.y}`);
        }
      });
    }
  });
}

test("cinq essais ratés, jamais six, et seulement pour les mots de passe", () => {
  const life = make(all);
  let most = 0;
  let banned = 0;
  run(life, 40, () => {
    for (const robot of life.robots) {
      if (robot.kind === "port") assert.equal(robot.tries, 0);
      most = Math.max(most, robot.tries);
      if (robot.mode === "out") banned++;
    }
  });
  assert.equal(most, TRIES);
  assert.ok(banned > 0);
});

test("porte ouverte : un mot de passe passe la peau, un port non", () => {
  const life = make({ ...all, key: false });
  run(life, 12);
  assert.ok(life.robots.some((robot) => robot.kind === "password" && robot.mode === "in"));
  assert.ok(life.robots.every((robot) => robot.kind === "password" || robot.mode !== "in"));
});

test("l'accès coupé revient au bout du compte à rebours", () => {
  const life = make(all);
  run(life, 1);
  assert.equal(life.left(), undefined);
  life.lock();
  life.flow(1 / 60);
  assert.ok(life.left()! > DELAY - 5);
  run(life, 1.5);
  assert.ok(life.look().line[1] > 100);
  run(life, 4);
  assert.equal(life.left(), undefined);
  assert.ok(life.look().line[1] < 1);
});

test("une image fixe est toujours la même", () => {
  const still = () => {
    const life = make(all);
    run(life, 3);
    return [...life.positions];
  };
  assert.deepEqual(still(), still());
});
