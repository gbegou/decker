import { afterEach, expect, test, vi } from "vitest";
import { addressOpener, SocketBackend } from "./socket";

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

test("once the program is gone, a call is answered that it stopped, whether it waited or came after", async () => {
  /** A socket that opens, says nothing, and closes when told. */
  class Silent {
    static readonly OPEN = 1;
    static last: Silent;
    readyState = 0;
    onopen = (): void => {};
    onclose = (): void => {};
    send = vi.fn();
    constructor() {
      Silent.last = this;
    }
  }
  vi.stubGlobal("WebSocket", Silent);
  const backend = new SocketBackend("ws://nowhere");
  const waited = backend.call({ type: "Bases" });
  Silent.last.readyState = 1;
  Silent.last.onopen();
  await vi.waitFor(() => expect(Silent.last.send).toHaveBeenCalledOnce());
  Silent.last.readyState = 3;
  Silent.last.onclose();
  const stopped = { type: "Failed", value: "decker serve has stopped" };
  expect(await waited).toEqual(stopped);
  expect(await backend.call({ type: "Bases" })).toEqual(stopped);
});
