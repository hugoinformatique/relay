import assert from "node:assert/strict";
import { test } from "node:test";
import { clock, DURATION, elapsedAt, LENGTH, minuteAt, nightAt, STEPS } from "./night.ts";

test("la nuit va de 22:40 à 07:00 et passe minuit", () => {
  assert.equal(clock(0), "22:40");
  assert.equal(clock(80), "00:00");
  assert.equal(clock(LENGTH), "07:00");
});

test("le Mac est ouvert le soir et le matin, fermé entre les deux", () => {
  assert.equal(nightAt(0).lid, 0);
  assert.equal(nightAt(250).lid, 1);
  assert.equal(nightAt(LENGTH).lid, 0);
  assert.deepEqual([0, 250, LENGTH].map((minute) => nightAt(minute).connected), [true, false, true]);
});

test("l'image change pendant que le Mac est fermé", () => {
  assert.equal(nightAt(LENGTH / 2).morning, false);
  assert.equal(nightAt(LENGTH / 2 + 1).morning, true);
  assert.equal(nightAt(LENGTH / 2 + 1).lid, 1);
});

test("le serveur avance pendant que le Mac est fermé et finit au matin", () => {
  assert.equal(nightAt(0).steps, 1);
  assert.ok(nightAt(300).steps > nightAt(60).steps);
  assert.equal(nightAt(LENGTH).steps, STEPS.length);
});

test("les heures affichées s'accordent avec les captures", () => {
  // Le chat du matin annonce 6 h 11 de travail, puis une relecture lancée depuis 4 min 37.
  assert.equal(clock(STEPS[3].at), "04:51");
  assert.equal(clock(STEPS[4].at), "06:55");
});

test("la lecture reprend à la minute laissée par la réglette", () => {
  assert.equal(minuteAt(0), 0);
  assert.equal(minuteAt(DURATION), LENGTH);
  for (const minute of [0, 10, 40, 200, 480, 499]) {
    assert.ok(Math.abs(minuteAt(elapsedAt(minute)) - minute) < 0.01);
  }
});
