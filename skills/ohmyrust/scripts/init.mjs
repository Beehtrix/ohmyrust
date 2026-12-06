#!/usr/bin/env node
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ASSETS_DIR = path.resolve(__dirname, "..", "assets");

function parseArgs(argv) {
  const opts = { cwd: process.cwd(), apply: false, force: false, json: false, linker: null, ci: null };
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "--apply") opts.apply = true;
    else if (arg === "--dry-run") opts.apply = false;
    else if (arg === "--force") opts.force = true;
    else if (arg === "--json") opts.json = true;
    else if (arg === "--cwd" && argv[i + 1]) {
      opts.cwd = path.resolve(argv[i + 1]);
      i += 1;
    } else if (arg.startsWith("--cwd=")) {
      opts.cwd = path.resolve(arg.slice("--cwd=".length));
    } else if (arg === "--linker" && argv[i + 1]) {
      opts.linker = argv[i + 1];
      i += 1;
    } else if (arg.startsWith("--linker=")) {
      opts.linker = arg.slice("--linker=".length);
    } else if (arg === "--ci" && argv[i + 1]) {
      opts.ci = argv[i + 1];
      i += 1;
    } else if (arg.startsWith("--ci=")) {
      opts.ci = arg.slice("--ci=".length);
    }
  }
  return opts;
}

export function defaultTargetTriple(platform = process.platform, arch = process.arch) {
  const isArm = arch === "arm64";
  if (platform === "darwin") return isArm ? "aarch64-apple-darwin" : "x86_64-apple-darwin";
  if (platform === "win32") return isArm ? "aarch64-pc-windows-msvc" : "x86_64-pc-windows-msvc";
  return isArm ? "aarch64-unknown-linux-gnu" : "x86_64-unknown-linux-gnu";
}

export function planInit(opts) {
  const cwd = path.resolve(opts.cwd || process.cwd());
  const cargoTomlPath = path.join(cwd, "Cargo.toml");
  if (!fs.existsSync(cargoTomlPath)) {
    return { status: "error", exit_code: 2, error: `No Cargo.toml found in ${cwd}`, actions: [] };
  }
  if (opts.linker && opts.linker !== "mold" && opts.linker !== "lld") {
    return { status: "error", exit_code: 2, error: `Invalid --linker '${opts.linker}'. Valid: mold, lld`, actions: [] };
  }
  if (opts.ci && opts.ci !== "github") {
    return { status: "error", exit_code: 2, error: `Invalid --ci '${opts.ci}'. Valid: github`, actions: [] };
  }

  const actions = [];
  const filesToCopy = [
    { asset: "clippy.toml", target: path.join(cwd, "clippy.toml") },
    { asset: "deny.toml", target: path.join(cwd, "deny.toml") },
    { asset: "justfile", target: path.join(cwd, "justfile") },
  ];

  for (const item of filesToCopy) {
    const exists = fs.existsSync(item.target);
    if (exists && !opts.force) {
      actions.push({ type: "skip", path: item.target, reason: "already exists" });
    } else {
      actions.push({
        type: exists ? "overwrite" : "create",
        path: item.target,
        content: fs.readFileSync(path.join(ASSETS_DIR, item.asset), "utf8"),
      });
    }
  }

  const cargoToml = fs.readFileSync(cargoTomlPath, "utf8");
  const isWorkspace = /\[workspace\]/m.test(cargoToml);
  const hasLints = /\[lints\./m.test(cargoToml) || /\[workspace\.lints/m.test(cargoToml);
  if (!hasLints) {
    let lintsSnippet = fs.readFileSync(path.join(ASSETS_DIR, "lints.toml"), "utf8");
    if (isWorkspace) {
      lintsSnippet = lintsSnippet
        .replace("[lints.rust]", "[workspace.lints.rust]")
        .replace("[lints.clippy]", "[workspace.lints.clippy]");
    }
    actions.push({
      type: "append",
      path: cargoTomlPath,
      content: `\n${lintsSnippet}`,
    });
  } else {
    actions.push({ type: "skip", path: cargoTomlPath, reason: "[lints] already present" });
  }

  if (opts.ci === "github") {
    const ciPath = path.join(cwd, ".github", "workflows", "ci.yml");
    if (fs.existsSync(ciPath) && !opts.force) {
      actions.push({ type: "skip", path: ciPath, reason: "already exists" });
    } else {
      actions.push({
        type: fs.existsSync(ciPath) ? "overwrite" : "create",
        path: ciPath,
        content: fs.readFileSync(path.join(ASSETS_DIR, "ci.yml"), "utf8"),
      });
    }
  }

  if (opts.linker === "mold" || opts.linker === "lld") {
    const cargoConfigPath = path.join(cwd, ".cargo", "config.toml");
    if (fs.existsSync(cargoConfigPath) && !opts.force) {
      actions.push({ type: "skip", path: cargoConfigPath, reason: "already exists" });
    } else {
      const ldFlag = opts.linker === "mold" ? "-fuse-ld=mold" : "-fuse-ld=lld";
      const targetTriple = defaultTargetTriple();
      const content = [
        `[target.${targetTriple}]`,
        'linker = "clang"',
        `rustflags = ["-C", "link-arg=${ldFlag}"]`,
        "",
      ].join("\n");
      actions.push({ type: fs.existsSync(cargoConfigPath) ? "overwrite" : "create", path: cargoConfigPath, content });
    }
  }

  const projectMetaPath = path.join(cwd, ".ohmyrust", "project.json");
  if (fs.existsSync(projectMetaPath) && !opts.force) {
    actions.push({ type: "skip", path: projectMetaPath, reason: "already exists" });
  } else {
    actions.push({
      type: fs.existsSync(projectMetaPath) ? "overwrite" : "create",
      path: projectMetaPath,
      content:
        JSON.stringify(
          {
            workspace: isWorkspace,
            lints: "beautiful-rust",
            linker: opts.linker || null,
            ci: opts.ci || null,
            updated_at: new Date().toISOString(),
          },
          null,
          2
        ) + "\n",
    });
  }

  if (opts.apply) {
    for (const action of actions) {
      if (action.type === "skip") continue;
      fs.mkdirSync(path.dirname(action.path), { recursive: true });
      if (action.type === "append") {
        fs.appendFileSync(action.path, action.content, "utf8");
      } else {
        fs.writeFileSync(action.path, action.content, "utf8");
      }
    }
  }

  return {
    status: "ok",
    exit_code: 0,
    applied: Boolean(opts.apply),
    cwd,
    actions: actions.map(({ type, path: p, reason }) => ({ type, path: p, ...(reason ? { reason } : {}) })),
  };
}

const isMain = process.argv[1] && path.resolve(process.argv[1]) === path.resolve(fileURLToPath(import.meta.url));
if (isMain) {
  const opts = parseArgs(process.argv.slice(2));
  const result = planInit(opts);
  if (opts.json) {
    console.log(JSON.stringify(result, null, 2));
  } else if (result.status === "error") {
    console.error(`Error: ${result.error}`);
  } else {
    console.log(`ohmyrust init (${result.applied ? "APPLIED" : "DRY-RUN"}) — ${result.cwd}`);
    for (const a of result.actions) {
      console.log(`  - ${a.type.toUpperCase()}: ${a.path}${a.reason ? ` (${a.reason})` : ""}`);
    }
  }
  process.exit(result.exit_code);
}
