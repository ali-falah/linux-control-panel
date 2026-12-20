import { invoke } from '@tauri-apps/api/core';
import { statusStore } from '../stores/status.svelte.ts';
import { uiStore } from '../stores/ui.svelte.ts';
import { errorText } from './errors.ts';

interface InvokeSafeOptions {
  showToastOnError?: boolean;
  quiet?: boolean;
}

const SUDO_ERROR_HINTS = [
  'permission denied',
  'operation not permitted',
  'cannot open',
  'access denied',
  'not authorized',
  'polkit',
  'pkexec',
  'sudo',
  'eacces',
  'eperm',
];

function isSudoError(msg: string): boolean {
  const lower = msg.toLowerCase();
  return SUDO_ERROR_HINTS.some(h => lower.includes(h));
}

/**
 * Safely invokes a Tauri IPC command, catching unhandled errors,
 * logging output to statusStore, and optionally displaying user toast notifications.
 */
export async function invokeSafe<T>(
  command: string,
  args?: Record<string, unknown>,
  options: InvokeSafeOptions = {}
): Promise<T | null> {
  const { showToastOnError = false, quiet = false } = options;

  if (!quiet) {
    statusStore.setBusy(`Executing ${command}…`);
  }

  try {
    const result = await invoke<T>(command, args);
    if (!quiet) {
      statusStore.setLastCommand(command, 0, true);
    }
    return result;
  } catch (error: unknown) {
    const errorMessage = errorText(error) || 'IPC Command Execution Failed';
    
    if (!quiet) {
      statusStore.setLastCommand(command, 1, false);
    }

    if (showToastOnError) {
      if (isSudoError(errorMessage)) {
        uiStore.showToast(
          'Admin mode is off — turn it on in the status bar to continue',
          'warning',
          8000
        );
      } else {
        uiStore.showToast(`Error (${command}): ${errorMessage}`, 'error');
      }
    }

    console.error(`[IPC Error] Command '${command}' failed:`, error);
    return null;
  } finally {
    if (!quiet) {
      statusStore.clearBusy();
    }
  }
}
