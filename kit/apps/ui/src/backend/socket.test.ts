import { afterEach, expect, test, vi } from "vitest";
import { addressOpener } from "./socket";

afterEach(() => {
  delete (globalThis as { deckerAddresses?: string[] }).deckerAddresses;
  vi.unstubAllGlobals();
});

test("with addresses=keep an address is noted, not opened", () => {
  const open = vi.fn();
  vi.stubGlobal("window", { open });
  const opener = addressOpener("?serve=4780&addresses=keep");
  opener("https://example.org");
  opener("https://typst.app");
  expect((globalThis as { deckerAddresses?: string[] }).deckerAddresses).toEqual(["https://example.org", "https://typst.app"]);
  expect(open).not.toHaveBeenCalled();
});

test("otherwise an address opens in a new tab", () => {
  const open = vi.fn();
  vi.stubGlobal("window", { open });
  addressOpener("?serve=4780")("https://example.org");
  expect(open).toHaveBeenCalledWith("https://example.org", "_blank", "noopener");
});
