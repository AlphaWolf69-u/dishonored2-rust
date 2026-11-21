import { spawn } from "node:child_process";
import readline from "node:readline";

const args = process.argv.slice(2);
const value = (name) => {
  const index = args.indexOf(name);
  return index >= 0 ? args[index + 1] : undefined;
};

const threadId = value("--thread-id");
const message = value("--message");
const cwd = value("--cwd") ?? process.cwd();

if (!threadId || !message) {
  throw new Error("Usage: codex-resume-thread.mjs --thread-id ID --message TEXT [--cwd PATH]");
}

const server = spawn("codex", ["app-server", "proxy"], {
  cwd,
  stdio: ["pipe", "pipe", "inherit"],
  windowsHide: true,
});

let nextId = 1;
const pending = new Map();
const lines = readline.createInterface({ input: server.stdout });

const request = (method, params) => new Promise((resolve, reject) => {
  const id = nextId++;
  pending.set(id, { resolve, reject });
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
    clientInfo: { name: "dh2-build-resume", version: "1.0.0" },
  });
  await request("turn/start", {
    threadId,
    cwd,
    input: [{ type: "text", text: message }],
  });
  server.stdin.end();
} catch (error) {
  server.kill();
  console.error(`Codex app-server resume failed: ${error.message}`);
  process.exitCode = 1;
}
