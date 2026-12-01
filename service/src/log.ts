// Structured, one-line JSON logs. Callers pass ids (licenseId, paymentIntentId, eventId) only:
// never secrets, license keys, client secrets or email addresses.

export type LogLevel = "debug" | "info" | "warn" | "error";
export type Logger = (level: LogLevel, event: string, fields?: Record<string, unknown>) => void;

export const consoleLogger: Logger = (level, event, fields) => {
  const line = JSON.stringify({ level, event, ...fields });
  if (level === "error") console.error(line);
  else if (level === "warn") console.warn(line);
  else console.log(line);
};

export const silentLogger: Logger = () => {};

/** Error text that is safe to log: the message only (no stack, no request payloads). */
export function errorMessage(err: unknown): string {
  return err instanceof Error ? err.message : String(err);
}
