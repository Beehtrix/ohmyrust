#!/usr/bin/env node
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

function parseArgs(argv) {
  const opts = { cwd: process.cwd(), json: false };
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "--json") {
      opts.json = true;
    } else if (arg === "--cwd" && argv[i + 1]) {
      opts.cwd = path.resolve(argv[i + 1]);
      i += 1;
    } else if (arg.startsWith("--cwd=")) {
      opts.cwd = path.resolve(arg.slice("--cwd=".length));
    }
  }
  return opts;
}

function probeCommand(cmd, args = ["--version"]) {
  try {
    const out = execFileSync(cmd, args, {
      encoding: "utf8",
      stdio: ["ignore", "pipe", "pipe"],
      timeout: 4000,
    });
    const firstLine = out.trim().split(/\r?\n/)[0] || "installed";
    return { installed: true, version: firstLine };
  } catch {
    return { installed: false, version: null };
  }
}

function readTextSafe(filePath) {
  try {
    return fs.readFileSync(filePath, "utf8");
  } catch {
    return null;
  }
}

function extractRustcWrappers(tomlText) {
  if (!tomlText) return [];
  const wrappers = [];
  const regex = /^\s*rustc-wrapper\s*=\s*["']([^"']+)["']/gm;
  let match;
  while ((match = regex.exec(tomlText)) !== null) {
    wrappers.push(match[1]);
  }
  return wrappers;
}

function inspectProject(cwd) {
  const cargoTomlPath = path.join(cwd, "Cargo.toml");
  const cargoToml = readTextSafe(cargoTomlPath);
  const hasCargoToml = cargoToml !== null;

  const hasClippyToml =
    fs.existsSync(path.join(cwd, "clippy.toml")) ||
    fs.existsSync(path.join(cwd, ".clippy.toml"));
  const hasDenyToml = fs.existsSync(path.join(cwd, "deny.toml"));
  const hasJustfile = fs.existsSync(path.join(cwd, "justfile")) || fs.existsSync(path.join(cwd, "Justfile"));
  const hasRustToolchain =
    fs.existsSync(path.join(cwd, "rust-toolchain.toml")) ||
    fs.existsSync(path.join(cwd, "rust-toolchain"));
  const hasCargoLock = fs.existsSync(path.join(cwd, "Cargo.lock"));
  const hasLintsSection = Boolean(
    cargoToml && (/\[lints\./m.test(cargoToml) || /\[workspace\.lints/m.test(cargoToml))
  );
  const isWorkspace = Boolean(cargoToml && /\[workspace\]/m.test(cargoToml));
  const hasLibTarget = Boolean(
    cargoToml && (/\[lib\]/m.test(cargoToml) || fs.existsSync(path.join(cwd, "src", "lib.rs")))
  );
  const tokioFullInLib = Boolean(
    hasLibTarget &&
      cargoToml &&
      /tokio\s*=\s*\{[^}]*features\s*=\s*\[[^\]]*"full"[^\]]*\]/.test(cargoToml)
  );

  const projectCargoConfig = readTextSafe(path.join(cwd, ".cargo", "config.toml"));
  const homeCargoConfig = readTextSafe(path.join(os.homedir(), ".cargo", "config.toml"));

  const wrapperSources = [];
  if (process.env.RUSTC_WRAPPER) {
    wrapperSources.push({ source: "env:RUSTC_WRAPPER", value: process.env.RUSTC_WRAPPER });
  }
  for (const w of extractRustcWrappers(projectCargoConfig)) {
    wrapperSources.push({ source: "project:.cargo/config.toml", value: w });
  }
  for (const w of extractRustcWrappers(homeCargoConfig)) {
    wrapperSources.push({ source: "home:~/.cargo/config.toml", value: w });
  }

  const uniqueWrappers = [...new Set(wrapperSources.map((w) => path.basename(w.value)))];
  const wrapperConflict = uniqueWrappers.length > 1;

  const workflowsDir = path.join(cwd, ".github", "workflows");
  let ciCache = null;
  if (fs.existsSync(workflowsDir)) {
    for (const entry of fs.readdirSync(workflowsDir)) {
      if (!entry.endsWith(".yml") && !entry.endsWith(".yaml")) continue;
      const content = readTextSafe(path.join(workflowsDir, entry));
      if (!content) continue;
      if (content.includes("Swatinem/rust-cache")) ciCache = "Swatinem/rust-cache";
      if (content.includes("kunobi-ninja/kache-action")) ciCache = "kunobi-ninja/kache-action";
    }
  }

  let projectMemory = null;
  const memoryRaw = readTextSafe(path.join(cwd, ".ohmyrust", "project.json"));
  if (memoryRaw) {
    try {
      projectMemory = JSON.parse(memoryRaw);
    } catch {
      projectMemory = { parse_error: true };
    }
  }

  return {
    cwd,
    is_rust_project: hasCargoToml,
    is_workspace: isWorkspace,
    tokio_full_in_lib: tokioFullInLib,
    has_cargo_lock: hasCargoLock,
    has_rust_toolchain: hasRustToolchain,
    has_clippy_toml: hasClippyToml,
    has_lints_section: hasLintsSection,
    has_deny_toml: hasDenyToml,
    has_justfile: hasJustfile,
    ci_cache: ciCache,
    project_memory: projectMemory,
    rustc_wrappers: wrapperSources,
    rustc_wrapper_conflict: wrapperConflict,
  };
}

export function runDoctor(opts = { cwd: process.cwd() }) {
  const core = {
    rustc: probeCommand("rustc"),
    cargo: probeCommand("cargo"),
    rustfmt: probeCommand("rustfmt"),
    clippy: probeCommand("cargo", ["clippy", "--version"]),
  };

  const tooling = {
    build_and_cache: {
      kache: probeCommand("kache"),
      cargo_gc: probeCommand("cargo", ["gc", "--version"]),
      cargo_steward: probeCommand("cargo", ["steward", "--version"]),
      cargo_hakari: probeCommand("cargo", ["hakari", "--version"]),
      sccache: probeCommand("sccache"),
      mold: probeCommand("mold"),
      lld: probeCommand("ld.lld"),
    },
    fast_iteration: {
      blaze: probeCommand("blaze"),
      relax: probeCommand("relax", ["--help"]),
      bacon: probeCommand("bacon"),
      cargo_nextest: probeCommand("cargo", ["nextest", "--version"]),
      just: probeCommand("just"),
    },
    quality_and_security: {
      cargo_deny: probeCommand("cargo", ["deny", "--version"]),
      cargo_audit: probeCommand("cargo", ["audit", "--version"]),
      cargo_machete: probeCommand("cargo", ["machete", "--version"]),
      cargo_llvm_cov: probeCommand("cargo", ["llvm-cov", "--version"]),
      cargo_mutants: probeCommand("cargo", ["mutants", "--version"]),
      cargo_semver_checks: probeCommand("cargo", ["semver-checks", "--version"]),
    },
    porting: {
      rust_anything: probeCommand("rust-anything"),
      fast_anything: probeCommand("fast-anything"),
    },
  };

  const project = inspectProject(opts.cwd);
  const blocking = [];
  const degraded = [];

  if (!core.rustc.installed || !core.cargo.installed) {
    blocking.push("Missing core Rust toolchain (rustc/cargo). Install via rustup.");
  }
  if (project.rustc_wrapper_conflict) {
    blocking.push(
      `Multiple RUSTC_WRAPPER tools configured (${project.rustc_wrappers
        .map((w) => `${w.source}=${w.value}`)
        .join(", ")}). Keep only one.`
    );
  }

  for (const [group, tools] of Object.entries(tooling)) {
    for (const [name, info] of Object.entries(tools)) {
      if (!info.installed) {
        degraded.push(`${group}.${name}`);
      }
    }
  }

  const recommendations = [];
  if (project.is_rust_project) {
    if (!project.has_clippy_toml) {
      recommendations.push("Add clippy.toml (assets/clippy.toml) for BeautifulRust rules.");
    }
    if (!project.has_lints_section) {
      recommendations.push("Add [lints] section (assets/lints.toml) to Cargo.toml.");
    }
    if (!project.has_deny_toml) {
      recommendations.push("Consider deny.toml + cargo-deny for supply-chain checks.");
    }
    if (project.tokio_full_in_lib) {
      recommendations.push("Library crate uses tokio features=[\"full\"]; trim to only required features.");
    }
    if (project.is_workspace && !tooling.build_and_cache.cargo_hakari.installed) {
      recommendations.push("Workspace detected; consider cargo-hakari if feature unification slows builds.");
    }
  }

  return {
    status: blocking.length > 0 ? "issues" : "ok",
    exit_code: blocking.length > 0 ? 2 : 0,
    core,
    tooling,
    project,
    blocking,
    degraded,
    recommendations,
  };
}

function formatHuman(report) {
  const lines = [];
  lines.push(`ohmyrust doctor — status: ${report.status.toUpperCase()}`);
  lines.push(`cwd: ${report.project.cwd} (rust project: ${report.project.is_rust_project})`);
  lines.push("");
  lines.push("Core toolchain:");
  for (const [name, info] of Object.entries(report.core)) {
    lines.push(`  - ${name}: ${info.installed ? info.version : "MISSING"}`);
  }
  lines.push("");
  lines.push("Optional tooling:");
  for (const [group, tools] of Object.entries(report.tooling)) {
    const summary = Object.entries(tools)
      .map(([k, v]) => `${k}=${v.installed ? "yes" : "no"}`)
      .join(", ");
    lines.push(`  - ${group}: ${summary}`);
  }
  if (report.blocking.length > 0) {
    lines.push("");
    lines.push("BLOCKING:");
    for (const b of report.blocking) lines.push(`  ! ${b}`);
  }
  if (report.recommendations.length > 0) {
    lines.push("");
    lines.push("Recommendations:");
    for (const r of report.recommendations) lines.push(`  * ${r}`);
  }
  return lines.join("\n");
}

const isMain = process.argv[1] && path.resolve(process.argv[1]) === path.resolve(fileURLToPath(import.meta.url));
if (isMain) {
  const opts = parseArgs(process.argv.slice(2));
  const report = runDoctor(opts);
  console.log(opts.json ? JSON.stringify(report, null, 2) : formatHuman(report));
  process.exit(report.exit_code);
}
