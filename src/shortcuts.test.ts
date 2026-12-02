import { expect, it } from "vitest";
import { appShortcut } from "./shortcuts";

const key = (key: string, overrides: Partial<KeyboardEvent> = {}) => ({
  key,
  ctrlKey: true,
  metaKey: false,
  shiftKey: false,
  altKey: false,
  isComposing: false,
  repeat: false,
  ...overrides,
});
it("routes find and new on Windows/Linux and macOS, keeping the search alias", () => {
  expect(appShortcut(key("f"))).toBe("search");
  expect(appShortcut(key("F", { ctrlKey: false, metaKey: true }))).toBe(
    "search",
  );
  expect(appShortcut(key("k"))).toBe("search");
  expect(appShortcut(key("n"))).toBe("add");
  expect(appShortcut(key("n", { ctrlKey: false, metaKey: true }))).toBe("add");
  expect(appShortcut(key("p"))).toBe("palette");
  expect(appShortcut(key("i"))).toBe("assistant");
  expect(appShortcut(key("i", { ctrlKey: false, metaKey: true }))).toBe(
    "assistant",
  );
});
it("preserves modified browser/system shortcuts and ignores composing or held keys", () => {
  for (const overrides of [
    { ctrlKey: false },
    { shiftKey: true },
    { altKey: true },
    { isComposing: true },
    { repeat: true },
  ]) {
    expect(appShortcut(key("f", overrides))).toBeNull();
    expect(appShortcut(key("n", overrides))).toBeNull();
  }
});
