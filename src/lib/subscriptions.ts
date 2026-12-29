/** Collect async event subscriptions and drop any that arrive after cleanup. */
export function createSubscriptions() {
  const stops: (() => void)[] = [];
  let closed = false;
  return {
    async add(pending: Promise<() => void>): Promise<void> {
      const stop = await pending;
      if (closed) stop();
      else stops.push(stop);
    },
    close(): void {
      closed = true;
      stops.splice(0).forEach((stop) => stop());
    },
  };
}
