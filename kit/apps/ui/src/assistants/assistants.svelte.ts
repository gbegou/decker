// The assistants (programs that run a language model, chosen by the person) that work on
// what this window has open.
//
// The host says how it stands with each, in full, each time something changes (see
// kit/crates/decker-host/src/assistants.rs). This class keeps the last word on each, and
// sends the person's answers.

import type { Backend } from "../backend/backend";
import type { AssistantState } from "../wire/AssistantState";
import type { Call } from "../wire/Call";
import type { PersonSaid } from "../wire/PersonSaid";
import type { SessionId } from "../wire/SessionId";

/** The assistants after a piece of news. One whose program ended goes. */
export function after(known: AssistantState[], news: AssistantState): AssistantState[] {
  if (news.standing === "Gone") return known.filter((one) => one.id !== news.id);
  // Each keeps its place: a line that jumps cannot be clicked.
  if (!known.some((one) => one.id === news.id)) return [...known, news];
  return known.map((one) => (one.id === news.id ? news : one));
}

/** The assistants of one open document or presentation. */
export class Assistants {
  /** How it stands with each. */
  all = $state<AssistantState[]>([]);

  constructor(
    private backend: Backend,
    private session: SessionId,
  ) {}

  /** Starts hearing the pushes of the session; gives the function that stops it. */
  listen(): () => void {
    return this.backend.listen((push) => {
      if (push.session === this.session && push.event.type === "Assistant") this.all = after(this.all, push.event.value);
    });
  }

  /** Answers what an assistant asks. */
  answer(id: string, question: number, said: PersonSaid): void {
    this.send({ type: "AnswerAssistant", value: { id, question, said } });
  }

  /** Stops an assistant, or lets it back in. */
  stop(id: string, stop: boolean): void {
    this.send({ type: "StopAssistant", value: { id, stop } });
  }

  /** Sends a call. The push that follows shows what became of it. */
  private send(call: Call): void {
    this.backend.call(call).catch((error: unknown) => console.error(error));
  }
}
