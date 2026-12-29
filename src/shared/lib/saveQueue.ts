/**
 * Saves one after the other. Whoever asks while one is running shares the next one, and that
 * takes the state as it is then: ten changes in a row are two saves, and the last one is right.
 */
export class SaveQueue<T> {
  private running: Promise<T> | null = null;
  private next: Promise<T> | null = null;

  constructor(private readonly save: () => Promise<T>) {}

  run(): Promise<T> {
    if (this.running) {
      const again = () => {
        this.next = null;
        return this.run();
      };
      return (this.next ??= this.running.then(again, again));
    }
    const done = () => {
      if (this.running === now) this.running = null;
    };
    const now = this.save();
    this.running = now;
    void now.then(done, done);
    return now;
  }
}
