import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import { join } from "node:path";
import readline from "node:readline";

const args = process.argv.slice(2);
const value = (name) => {
  const index = args.indexOf(name);
  return index >= 0 ? args[index + 1] : undefined;
};

const threadId = value("--thread-id");
const message = value("--message");
const serverPath = value("--server-path")
  ?? process.env.CODEX_APP_TOOLS_SERVER_PATH
  ?? join(process.env.TEMP ?? process.cwd(), "codex-app-tools-server.mjs");

if (!threadId || !message || !existsSync(serverPath)) {
  throw new Error("Usage: codex-app-notify.mjs --thread-id ID --message TEXT --server-path PATH");
}

const server = spawn(process.execPath, [serverPath], {
  stdio: ["pipe", "pipe", "inherit"],
  windowsHide: true,
  // This notifier is already an out-of-process client.  Setting the
  // deferred flag here turns an accepted notification into a message that
  // waits behind the current writer.  Leave it unset so the desktop app can
  // deliver the start/finish event as soon as the queue accepts it.
  env: Object.fromEntries(
    Object.entries(process.env).filter(([name]) => name !== "CODEX_APP_TOOLS_DEFERRED"),
  ),
});

let nextId = 1;
const pending = new Map();
const lines = readline.createInterface({ input: server.stdout });

const request = (method, params, timeoutMilliseconds = 15000) => new Promise((resolve, reject) => {
  const id = nextId++;
  const timeout = setTimeout(() => {
    pending.delete(id);
    reject(new Error(`${method} timed out after ${timeoutMilliseconds} ms`));
  }, timeoutMilliseconds);
  pending.set(id, {
    resolve: (result) => {
      clearTimeout(timeout);
      resolve(result);
    },
    reject: (error) => {
      clearTimeout(timeout);
      reject(error);
    },
  });
  server.stdin.write(`${JSON.stringify({ jsonrpc: "2.0", id, method, params })}\n`);
});

lines.on("line", (line) => {
  let value;
  try { value = JSON.parse(line); } catch { return; }
  if (value.id === undefined) return;
  const item = pending.get(value.id);
  if (!item) return;
  pending.delete(value.id);
  if (value.error) item.reject(new Error(JSON.stringify(value.error)));
  else item.resolve(value.result);
});

server.on("error", (error) => {
  for (const item of pending.values()) item.reject(error);
  pending.clear();
});

try {
  await request("initialize", {
    protocolVersion: "2025-06-18",
    capabilities: {},
    clientInfo: { name: "dh2-command-notifier", version: "1.0.0" },
  });
  const result = await request("tools/call", {
    name: "send_message_to_thread",
    arguments: { threadId, prompt: message },
    _meta: { threadId },
  });
  if (result?.isError) {
    throw new Error(JSON.stringify(result));
  }
  console.log(JSON.stringify(result));
  server.stdin.end();
} catch (error) {
  server.kill();
  console.error(`Codex app notification failed for ${threadId}: ${error.message}`);
  process.exitCode = 1;
}
