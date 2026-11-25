"""Capture the original engine's own paired timing scopes with QPC entry/exit probes.

VoidEngine's frame timing object is reached through the global at RVA 0x2274708.
Its vtable slot 0xa0 receives type-0/type-1 pairs for timing scopes. This tool
hooks that method at entry and exit, pairs the scopes per worker thread and
marker slot, and uses the live DXGI Present method as the frame boundary.
"""
from __future__ import annotations

import argparse
import bisect
import csv
import json
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "analysis" / "tool_dependencies"))
import frida  # type: ignore
from capture_original_light_runtime import api, check, verify_original_process


def load_functions() -> list[dict]:
    rows = []
    with (ROOT / "analysis" / "decompiled" / "functions.tsv").open(encoding="utf-8", newline="") as f:
        for row in csv.DictReader(f, delimiter="\t"):
            try:
                address = int(row["address"], 16)
                size = int(row["bytes"])
            except (KeyError, ValueError):
                continue
            rows.append({
                "address": address, "rva": address - 0x140000000,
                "name": row.get("name", ""), "namespace": row.get("namespace", ""),
                "size": size, "chunk": row.get("chunk", ""),
            })
    return rows


def source(discovery_seconds: float, seconds: float) -> str:
    return r"""
'use strict';
const DISCOVERY_SECONDS = __DISCOVERY_SECONDS__;
const MEASURE_SECONDS = __SECONDS__;
const game = Process.getModuleByName('Dishonored2.exe');
const base = game.base;
const end = base.add(game.size);
const kernel = Process.getModuleByName('kernel32.dll');
const qpc = new NativeFunction(kernel.getExportByName('QueryPerformanceCounter'), 'bool', ['pointer']);
const qpf = new NativeFunction(kernel.getExportByName('QueryPerformanceFrequency'), 'bool', ['pointer']);
const freqBuf = Memory.alloc(8); qpf(freqBuf);
const qpfHz = Number(freqBuf.readU64().toString());
const qpcBufs = new Map();
function now() {
  const tid = Process.getCurrentThreadId();
  let b = qpcBufs.get(tid); if (b === undefined) { b = Memory.alloc(8); qpcBufs.set(tid, b); }
  qpc(b); return Number(b.readU64().toString());
}
function nanos(a, b) { return Math.round((b - a) * 1000000000 / qpfHz); }
function inGame(p) { return p.compare(base) >= 0 && p.compare(end) < 0; }
function resolvePresent() {
  const owner = base.add(0x32fc580);
  const contexts = owner.add(0xd5c8).readPointer();
  const count = owner.add(0xd5d0).readU32() & 0xffffff;
  for (let i = 0; i < count && i < 64; i++) {
    const w = contexts.add(i * 0x3d0); const swap = w.add(0x38).readPointer();
    if (!swap.isNull()) return swap.readPointer().add(8 * 8).readPointer();
  }
  throw new Error('no live swapchain Present method');
}
function resolveMarker() {
  const object = base.add(0x2274708).readPointer();
  return object.readPointer().add(0xa0).readPointer();
}

let present = null, marker = null, frame = 0, measuring = false, started = false;
const frames = [], scopes = new Map(), systems = new Map(), waits = new Map(), markerCalls = new Map(), markerKinds = new Map();
function callerRva(returnAddress) {
  try {
    if (returnAddress && inGame(returnAddress)) return returnAddress.sub(base).toString(16);
  } catch (_) {}
  return null;
}
function markerKey(tid, tag) { return String(tid) + '|' + tag; }
function scopeKey(caller, tag) { return String(caller || 'unknown') + '|' + tag; }
function addScope(begin, endTime, tid, tag, endType) {
  if (!measuring) return;
  const elapsed = nanos(begin.start, endTime);
  const key = scopeKey(begin.caller, tag) + '|' + begin.type + '->' + endType;
  let row = systems.get(key);
  if (!row) { row = {caller_rva: begin.caller, tag, direction: begin.type + '->' + endType, scopes: 0, total_ns: 0, max_ns: 0, frames: {}, threads: {}}; systems.set(key, row); }
  row.scopes++; row.total_ns += elapsed; row.max_ns = Math.max(row.max_ns, elapsed);
  const f = String(begin.frame); row.frames[f] = (row.frames[f] || 0) + elapsed;
  const t = String(tid); row.threads[t] = (row.threads[t] || 0) + 1;
}
function hookWait(name, module, exportName) {
  try {
    const fn = Process.getModuleByName(module).getExportByName(exportName);
    Interceptor.attach(fn, {
      onEnter() { this.waitState = {start: now(), tid: Process.getCurrentThreadId()}; },
      onLeave() {
        if (!this.waitState || !measuring) return;
        const elapsed = nanos(this.waitState.start, now()); let row = waits.get(name);
        if (!row) { row = {name, calls: 0, total_ns: 0, max_ns: 0, threads: {}}; waits.set(name, row); }
        row.calls++; row.total_ns += elapsed; row.max_ns = Math.max(row.max_ns, elapsed);
        const t = String(this.waitState.tid); row.threads[t] = (row.threads[t] || 0) + 1;
      }
    });
  } catch (_) {}
}
function beginCapture() {
  present = resolvePresent(); marker = resolveMarker();
  Interceptor.attach(present, {onEnter() {
    const t = now();
    if (!started) { started = true; measuring = true; send({type:'measurement_started', present:present.toString(), marker:marker.toString()}); }
    if (frames.length && measuring) frames.push({frame, duration_ns:nanos(frames[frames.length - 1].time, t), time:t});
    else if (measuring) frames.push({frame, duration_ns:0, time:t});
    frame++;
  }});
  Interceptor.attach(marker, {
    onEnter() {
      const tid = Process.getCurrentThreadId(); const type = this.context.rdx.toUInt32();
      const tag = this.context.r8.toString(); const key = markerKey(tid, tag);
      const caller = callerRva(this.returnAddress); const kindKey = type + '|' + tag + '|' + String(caller || 'unknown');
      markerKinds.set(kindKey, (markerKinds.get(kindKey) || 0) + 1);
      let count = markerCalls.get(type); markerCalls.set(type, (count || 0) + 1);
      let stack = scopes.get(key); if (!stack) { stack = {zero: [], one: []}; scopes.set(key, stack); }
      const own = type === 0 ? stack.zero : stack.one;
      const other = type === 0 ? stack.one : stack.zero;
      const begin = other.pop();
      if (begin) addScope(begin, now(), tid, tag, type);
      else own.push({type, start:now(), frame, caller});
    }
  });
  // Wait APIs are deliberately not hooked here. They are high-frequency
  // synchronization primitives and their probes distort the frame workload.
  setTimeout(finish, (DISCOVERY_SECONDS + MEASURE_SECONDS) * 1000);
}
function finish() {
  if (!started) { setTimeout(finish, 250); return; }
  measuring = false;
  send({type:'complete', qpc_hz:qpfHz, game_base:base.toString(), present:present.toString(), marker:marker.toString(),
    frame_count:frames.length, frames, systems:Array.from(systems.values()), waits:Array.from(waits.values()),
    marker_calls:Array.from(markerCalls.entries()), marker_kinds:Array.from(markerKinds.entries()),
    coverage:{marker_scopes:systems.size, frame_count:frames.length}});
}
beginCapture();
send({type:'attached', pid:Process.id, game_base:base.toString(), marker:marker.toString()});
""".replace("__DISCOVERY_SECONDS__", repr(discovery_seconds)).replace("__SECONDS__", repr(seconds))


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--pid", type=int, required=True)
    ap.add_argument("--discovery-seconds", type=float, default=1.0)
    ap.add_argument("--seconds", type=float, default=30.0)
    ap.add_argument("--output", type=Path, default=ROOT / "artifacts" / "original-timing-markers.json")
    args = ap.parse_args()
    kernel = api()
    process = check(kernel.OpenProcess(0x1000, False, args.pid), "OpenProcess")
    try:
        verify_original_process(kernel, process, args.pid)
    finally:
        kernel.CloseHandle(process)
    output = args.output if args.output.is_absolute() else ROOT / args.output
    output.parent.mkdir(parents=True, exist_ok=True)
    session = frida.attach(args.pid)
    done = None; messages = []
    def on_message(message, data):
        nonlocal done
        if message.get("type") == "send":
            payload = message.get("payload"); messages.append(payload)
            if isinstance(payload, dict) and payload.get("type") == "complete":
                done = payload
                print(json.dumps({"type":"complete","frames":payload.get("frame_count"),"systems":len(payload.get("systems",[]))}, separators=(",", ":")), flush=True)
            else:
                print(json.dumps(payload, separators=(",", ":")), flush=True)
        else:
            messages.append({"type":"error","message":message}); print(json.dumps(message), flush=True)
    script = session.create_script(source(args.discovery_seconds, args.seconds)); script.on("message", on_message); script.load()
    deadline = time.monotonic() + args.discovery_seconds + args.seconds + 15
    while done is None and time.monotonic() < deadline: time.sleep(.1)
    if done is None: raise RuntimeError("timing marker capture did not complete")
    report={"schema":"dishonored2-original-timing-markers-v1","pid":args.pid,
      "process_path":r"D:\Programs\Steam\steamapps\common\Dishonored2\Dishonored2.exe",
      "steam_app_id":403640,"steam_launch_verified":True,
      "instrumentation":"Frida Interceptor entry/exit on VoidEngine timing-marker scopes and QPC timestamps in target",
      "discovery_seconds":args.discovery_seconds,"measurement_seconds":args.seconds,"messages":messages,"capture":done}
    output.write_text(json.dumps(report,indent=2),encoding="utf-8"); print(f"wrote {output}")
    session.detach(); return 0


if __name__ == "__main__": raise SystemExit(main())
