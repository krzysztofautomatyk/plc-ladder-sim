/**
 * What a screen reader says next. The drawings (networks, sequences, screens, charts) keep one focus and move a mark of
 * their own, which a reader cannot see; they tell here where the mark is now. `App.svelte` has the one region for it.
 */
class Announcer {
  text = $state("");
  private timer: ReturnType<typeof setTimeout> | undefined;

  /** The last text of a quick row counts: a key that is held down does not make a queue. */
  say(text: string) {
    clearTimeout(this.timer);
    this.timer = setTimeout(() => {
      // The same words again are only read when the text changes.
      this.text = this.text === text ? `${text}\u00a0` : text;
    }, 60);
  }
}

export const announcer = new Announcer();
export const say = (text: string) => announcer.say(text);
