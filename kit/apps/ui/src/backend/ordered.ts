/**
 * Keeps calls in the order they were made.
 *
 * The desktop apps hand each call to the Rust side with Tauri's `invoke`, and Tauri runs
 * the calls it receives on several threads at once. Two keys pressed quickly could then
 * reach the session in the wrong order (the letters of a word swapped, a letter typed
 * before the click that placed the caret). The browser backend does not have the problem:
 * its one connection is read one message at a time.
 *
 * `inOrder(send)` gives a function that sends a call only when the one before it has been
 * answered. A call that fails does not stop the ones after it. A call that does not answer
 * does: `slow` is told about it (see `watched`).
 */
export function inOrder<Asked, Answer>(
  send: (asked: Asked) => Promise<Answer>,
  slow?: { after: number; tell: (asked: Asked) => void },
): (asked: Asked) => Promise<Answer> {
  /** The answer of the last call sent, whatever it was: the next call waits for it. */
  let last: Promise<unknown> = Promise.resolve();
  return (asked) => {
    const answer = last.then(() => watched(send, asked, slow));
    // A failure is for whoever made that call; the queue itself goes on.
    last = answer.catch(() => undefined);
    return answer;
  };
}

/**
 * Sends one call, and when `slow` is given and the answer takes longer than `slow.after`
 * milliseconds, tells `slow.tell` once. Every call after it waits: a call that never answers
 * would stop the window without a word (keys typed would reach nothing), so it must at least
 * be said (see diagnosis/calls.ts).
 */
async function watched<Asked, Answer>(
  send: (asked: Asked) => Promise<Answer>,
  asked: Asked,
  slow?: { after: number; tell: (asked: Asked) => void },
): Promise<Answer> {
  const timer = slow ? setTimeout(() => slow.tell(asked), slow.after) : undefined;
  try {
    return await send(asked);
  } finally {
    clearTimeout(timer);
  }
}
