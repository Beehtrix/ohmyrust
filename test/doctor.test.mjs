import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { runDoctor } from "../skills/ohmyrust/scripts/doctor.mjs";
import { planInit } from "../skills/ohmyrust/scripts/init.mjs";
import { runAudit } from "../skills/ohmyrust/scripts/audit.mjs";
import { runGate } from "../skills/ohmyrust/scripts/gate.mjs";

const SKILL_DIR = path.resolve("skills/ohmyrust");

test("SKILL.md exists, stays under 500 lines, and has valid frontmatter", () => {
  const skillPath = path.join(SKILL_DIR, "SKILL.md");
  const content = fs.readFileSync(skillPath, "utf8");
  const lines = content.split(/\r?\n/);

  assert.ok(lines.length < 500, `SKILL.md should be <500 lines, got ${lines.length}`);
  assert.match(content, /^---\s*\nname:\s*ohmyrust\s*\ndescription:/);

  const descMatch = content.match(/^description:\s*(.+)$/m);
  assert.ok(descMatch, "description frontmatter line missing");
  assert.ok(descMatch[1].length <= 1024, "description must be <= 1024 chars");
  assert.doesNotMatch(descMatch[1], /[<>]/, "description must not contain XML tags");
});

test("all referenced Tier-3 files and assets exist", () => {
  const expected = [
    "agents/openai.yaml",
    "references/build-and-cache.md",
    "references/fast-iteration.md",
    "references/idiomatic-and-lints.md",
    "references/agent-pitfalls.md",
    "references/porting-to-rust.md",
    "references/crate-stack.md",
    "references/project-templates.md",
    "assets/clippy.toml",
    "assets/lints.toml",
    "assets/deny.toml",
    "assets/justfile",
    "assets/ci.yml",
    "scripts/doctor.mjs",
    "scripts/init.mjs",
    "scripts/audit.mjs",
    "scripts/gate.mjs",
  ];
  for (const rel of expected) {
    assert.ok(fs.existsSync(path.join(SKILL_DIR, rel)), `Missing ${rel}`);
  }
});

test("doctor detects Rust project, missing lints, and RUSTC_WRAPPER conflicts", () => {
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "ohmyrust-test-"));
  try {
    fs.writeFileSync(path.join(tmpDir, "Cargo.toml"), '[package]\nname = "demo"\nversion = "0.1.0"\n');
    fs.mkdirSync(path.join(tmpDir, ".cargo"));
    fs.writeFileSync(
      path.join(tmpDir, ".cargo", "config.toml"),
      '[build]\nrustc-wrapper = "kache"\nrustc-wrapper = "sccache"\n'
    );

    const report = runDoctor({ cwd: tmpDir });
    assert.equal(report.project.is_rust_project, true);
    assert.equal(report.project.has_clippy_toml, false);
    assert.equal(report.project.has_lints_section, false);
    assert.equal(report.project.rustc_wrapper_conflict, true);
    assert.equal(report.exit_code, 2);
    assert.ok(report.blocking.some((b) => b.includes("RUSTC_WRAPPER")));
  } finally {
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
});

test("init scaffolds clippy.toml, deny.toml, justfile, linker, and [lints] idempotently", () => {
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "ohmyrust-init-"));
  try {
    fs.writeFileSync(path.join(tmpDir, "Cargo.toml"), '[package]\nname = "demo"\nversion = "0.1.0"\n');

    const dry = planInit({ cwd: tmpDir, apply: false, linker: "mold" });
    assert.equal(dry.status, "ok");
    assert.equal(dry.applied, false);
    assert.equal(fs.existsSync(path.join(tmpDir, "clippy.toml")), false);

    const applied = planInit({ cwd: tmpDir, apply: true, linker: "mold" });
    assert.equal(applied.status, "ok");
    assert.equal(applied.applied, true);
    assert.ok(fs.existsSync(path.join(tmpDir, "clippy.toml")));
    assert.ok(fs.existsSync(path.join(tmpDir, "deny.toml")));
    assert.ok(fs.existsSync(path.join(tmpDir, "justfile")));
    assert.ok(fs.existsSync(path.join(tmpDir, ".cargo", "config.toml")));
    assert.match(fs.readFileSync(path.join(tmpDir, "Cargo.toml"), "utf8"), /\[lints\.clippy\]/);

    const second = planInit({ cwd: tmpDir, apply: true, linker: "mold" });
    assert.ok(second.actions.every((a) => a.type === "skip"));
  } finally {
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
});

test("gate fails cleanly with exit_code 2 when Cargo.toml is missing", () => {
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "ohmyrust-gate-"));
  try {
    const report = runGate({ cwd: tmpDir });
    assert.equal(report.status, "fail");
    assert.equal(report.exit_code, 2);
  } finally {
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
});

test("audit catches production unwrap and undocumented unsafe while allowing #[cfg(test)]", () => {
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "ohmyrust-audit-"));
  try {
    fs.mkdirSync(path.join(tmpDir, "src"));
    fs.writeFileSync(
      path.join(tmpDir, "src", "lib.rs"),
      [
        "pub fn bad() -> usize {",
        "  let v = Some(1).unwrap();",
        "  unsafe { v }",
        "}",
        "",
        "#[cfg(test)]",
        "mod tests {",
        "  #[test]",
        "  fn ok_in_test() {",
        "    assert_eq!(Some(1).unwrap(), 1);",
        "  }",
        "}",
      ].join("\n")
    );

    const report = runAudit({ cwd: tmpDir });
    assert.equal(report.status, "fail");
    assert.equal(report.exit_code, 2);
    assert.equal(report.errors, 2);
    assert.ok(report.findings.some((f) => f.rule === "PROD_UNWRAP" && f.line === 2));
    assert.ok(report.findings.some((f) => f.rule === "UNDOCUMENTED_UNSAFE" && f.line === 3));
  } finally {
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
});

test("init supports workspace [workspace.lints] and --ci github", () => {
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "ohmyrust-ws-"));
  try {
    fs.writeFileSync(path.join(tmpDir, "Cargo.toml"), '[workspace]\nmembers = ["crates/a"]\n');
    const res = planInit({ cwd: tmpDir, apply: true, ci: "github" });
    assert.equal(res.status, "ok");
    assert.match(fs.readFileSync(path.join(tmpDir, "Cargo.toml"), "utf8"), /\[workspace\.lints\.clippy\]/);
    assert.ok(fs.existsSync(path.join(tmpDir, ".github", "workflows", "ci.yml")));
  } finally {
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
});
