/**
 * Normalize an unknown thrown value into a display string. Tauri commands reject
 * with strings or Error-like objects, while plain JavaScript errors carry a
 * `message` property; everything else falls back to `String(error)`.
 */
export function errorText(error: unknown): string {
  if (typeof error === 'string') return error;
  if (error !== null && typeof error === 'object' && 'message' in error) {
    const message = (error as { message?: unknown }).message;
    if (typeof message === 'string' && message) return message;
  }
  return String(error);
}
