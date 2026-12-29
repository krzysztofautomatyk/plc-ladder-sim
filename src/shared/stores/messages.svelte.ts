/** What the application has told the user: the message on the screen and the ones before it. */

export interface Message {
  id: number;
  text: string;
  /** Something went wrong. It stays on the screen until somebody closes it. */
  problem: boolean;
  at: Date;
  /** The same text so many times in a row. */
  times: number;
}

/** Older ones go; the list is for the last minutes, the journal for the rest. */
const MOST = 100;

class Messages {
  shown = $state.raw<Message | null>(null);
  /** The newest one first. */
  list = $state.raw<Message[]>([]);
  /** Problems since the list was open last. */
  unread = $state(0);
  open = $state(false);
  private next = 1;

  /** An empty text takes the message off the screen; the list keeps it. */
  tell(text: string, problem: boolean) {
    if (!text) {
      this.shown = null;
      return;
    }
    const [last, ...before] = this.list;
    const again = last?.text === text && last.problem === problem;
    const message = { id: this.next++, text, problem, at: new Date(), times: again ? last.times + 1 : 1 };
    this.list = (again ? [message, ...before] : [message, ...this.list]).slice(0, MOST);
    this.shown = message;
    if (problem && !this.open) this.unread++;
  }

  toggle() {
    this.open = !this.open;
    this.unread = 0;
  }

  clear() {
    this.list = [];
    this.shown = null;
    this.unread = 0;
  }
}

export const messages = new Messages();
