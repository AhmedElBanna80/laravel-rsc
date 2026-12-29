// Programs that start others, such as Cargo: compilers and build scripts would go on without it.

import { spawn, spawnSync, type ChildProcess } from 'node:child_process';

/** Starts it in a process group of its own. */
export function startGroup(program: string, args: string[], cwd: string, stdin: 'ignore' | 'pipe' = 'ignore'): ChildProcess {
  return spawn(program, args, { cwd, stdio: [stdin, 'pipe', 'pipe'], detached: process.platform !== 'win32' });
}

/** Stops it and all that it has started. */
export function stopGroup({ pid, exitCode, signalCode }: ChildProcess): void {
  if (pid === undefined || exitCode !== null || signalCode !== null) return;
  if (process.platform === 'win32') return void spawnSync('taskkill', ['/pid', String(pid), '/t', '/f']);
  try {
    process.kill(-pid);
  } catch {
    // It has just ended.
  }
}
