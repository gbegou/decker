// Opening what an export wrote, in the program the person has for it.

import type { Call } from "../wire/Call";
import type { Reply } from "../wire/Reply";

/** Has the Rust side open what is at a path, or show it in its folder; throws why it could not. */
export async function openWritten(call: (call: Call) => Promise<Reply>, path: string, show: boolean): Promise<void> {
  const reply = await call({ type: "OpenExported", value: { path, show } });
  if (reply.type === "Failed") throw new Error(reply.value);
}
