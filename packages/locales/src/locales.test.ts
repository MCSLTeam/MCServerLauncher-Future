import assert from "node:assert/strict";
import test from "node:test";

import { enUS } from "./en-US.ts";
import { zhCN } from "./zh-CN.ts";

test("zh-CN and en-US have identical key sets", () => {
  const enKeys = Object.keys(enUS).sort();
  const zhKeys = Object.keys(zhCN).sort();
  assert.deepEqual(zhKeys, enKeys);
});
