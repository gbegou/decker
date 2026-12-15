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
 * answered. A call that fails does not stop the ones after it.
 */
export function inOrder<Asked, Answer>(send: (asked: Asked) => Promise<Answer>): (asked: Asked) => Promise<Answer> {
  /** The answer of the last call sent, whatever it was: the next call waits for it. */
  let last: Promise<unknown> = Promise.resolve();
  return (asked) => {
    const answer = last.then(() => send(asked));
    // A failure is for whoever made that call; the queue itself goes on.
    last = answer.catch(() => undefined);
    return answer;
  };
}
