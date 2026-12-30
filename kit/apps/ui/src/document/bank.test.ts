import { expect, test } from "vitest";
import type { Question } from "../wire/Question";
import { BankPicking, matching, pointsOf } from "./bank.svelte";

const question = (rank: number, text: string, tags: string[], points: number | null): Question => ({ rank, text, section: "Pipes", points, tags, values: [], has_solution: false });
const QUESTIONS = [question(0, "How fast?", ["easy"], 2), question(1, "What power?", ["hard"], null), question(2, "How far?", ["easy"], 1.5)];

test("questions are found by their words, their heading and their tags", () => {
  expect(matching(QUESTIONS, "").length).toBe(3);
  expect(matching(QUESTIONS, "easy PIPES far").map((one) => one.rank)).toEqual([2]);
  expect(pointsOf(QUESTIONS)).toBe(3.5);
});

test("the last bank opens again until it cannot be read", async () => {
  let asked = 0;
  let works = true;
  const brought: number[][] = [];
  const document = {
    refused: null as string | null,
    bank: async () => {
      if (!works) throw new Error("gone");
      return { title: "", questions: QUESTIONS, beside: [] };
    },
    bringQuestions: async (_: string, ranks: number[]) => {
      brought.push(ranks);
      return { count: 2, blocks: [], values: [["D", "Db"]] as [string, string][], missing: [], notations: [], definitions: [] };
    },
  };
  const picking = new BankPicking({ chooseDocument: async () => ((asked += 1), "bank.dkw") }, document);
  await picking.open();
  await picking.bring([2, 0]);
  expect(brought).toEqual([[0, 2]]);
  expect(picking.brought?.values).toEqual([["D", "Db"]]);
  works = false;
  await picking.open();
  expect(document.refused).toBe("gone");
  works = true;
  await picking.open();
  expect(asked).toBe(2);
});
