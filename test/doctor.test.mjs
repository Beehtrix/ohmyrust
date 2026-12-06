import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { runDoctor } from "../skills/ohmyrust/scripts/doctor.mjs";
import { defaultTargetTriple, planInit } from "../skills/ohmyrust/scripts/init.mjs";
import { runAudit } from "../skills/ohmyrust/scripts/audit.mjs";
import { runGate } from "../skills/ohmyrust/scripts/gate.mjs";
import { scaffoldProject } from "../skills/ohmyrust/scripts/scaffold.mjs";
import { runClean } from "../skills/ohmyrust/scripts/clean.mjs";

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
    "scripts/scaffold.mjs",
    "scripts/clean.mjs",
    "scripts/ohmyrust.mjs",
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

test("scaffold creates a complete cli project with .ohmyrust/project.json and clean audit", () => {
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "ohmyrust-new-"));
  try {
    const res = scaffoldProject({ kind: "cli", name: "demo-cli", dir: tmpDir });
    assert.equal(res.status, "ok");
    assert.ok(fs.existsSync(path.join(res.path, "Cargo.toml")));
    assert.ok(fs.existsSync(path.join(res.path, "src", "main.rs")));
    assert.ok(fs.existsSync(path.join(res.path, ".ohmyrust", "project.json")));

    const audit = runAudit({ cwd: res.path });
    assert.equal(audit.status, "pass");
    assert.equal(audit.score, 100);
  } finally {
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
});

test("audit flags SILENT_ERROR_DROP, UNPINNED_GIT_DEP, and TOKIO_FULL_IN_LIB", () => {
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "ohmyrust-rules-"));
  try {
    fs.mkdirSync(path.join(tmpDir, "src"));
    fs.writeFileSync(
      path.join(tmpDir, "Cargo.toml"),
      [
        '[package]\nname = "libdemo"\nversion = "0.1.0"',
        "[dependencies]",
        'rune = { git = "https://github.com/anomalyco/rune" }',
        'tokio = { version = "1", features = ["full"] }',
      ].join("\n")
    );
    fs.writeFileSync(
      path.join(tmpDir, "src", "lib.rs"),
      "pub fn drop_err(tx: std::sync::mpsc::Sender<u8>) {\n  let _ = tx.send(1);\n}\n"
    );

    const audit = runAudit({ cwd: tmpDir });
    assert.equal(audit.status, "fail");
    assert.ok(audit.score < 100);
    assert.ok(audit.findings.some((f) => f.rule === "SILENT_ERROR_DROP"));
    assert.ok(audit.findings.some((f) => f.rule === "UNPINNED_GIT_DEP"));
    assert.ok(audit.findings.some((f) => f.rule === "TOKIO_FULL_IN_LIB"));
  } finally {
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
});

test("clean reports target size accurately in dry-run", () => {
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "ohmyrust-clean-"));
  try {
    fs.mkdirSync(path.join(tmpDir, "target"));
    fs.writeFileSync(path.join(tmpDir, "target", "blob.bin"), Buffer.alloc(1024 * 1024));
    const report = runClean({ cwd: tmpDir, apply: false });
    assert.equal(report.target_exists, true);
    assert.ok(report.target_mb_before >= 1);
    assert.equal(report.applied, false);
  } finally {
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
});

test("ohmyrust.mjs dispatcher prints help and bin/install.js supports --dry-run", () => {
  const helpOut = execFileSync(process.execPath, ["skills/ohmyrust/scripts/ohmyrust.mjs", "--help"], {
    encoding: "utf8",
  });
  assert.match(helpOut, /Commands:/);
  assert.match(helpOut, /scaffold\.mjs|new/);

  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "ohmyrust-install-"));
  try {
    const dryOut = execFileSync(
      process.execPath,
      ["bin/install.js", "--project", tmpDir, "--target", "copilot", "--dry-run"],
      { encoding: "utf8" }
    );
    assert.match(dryOut, /\[dry-run\]/);
    assert.match(dryOut, /\.github[\/\\]skills[\/\\]ohmyrust/);
    assert.equal(fs.existsSync(path.join(tmpDir, ".github", "skills", "ohmyrust")), false);
  } finally {
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
});

test("audit flags PROD_PANIC_MACRO and respects justified waivers in .ohmyrust/project.json", () => {
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "ohmyrust-waiver-"));
  try {
    fs.mkdirSync(path.join(tmpDir, "src"));
    fs.writeFileSync(
      path.join(tmpDir, "src", "lib.rs"),
      'pub fn fail_fast() {\n  panic!("boom");\n}\n'
    );

    const before = runAudit({ cwd: tmpDir });
    assert.equal(before.status, "fail");
    assert.ok(before.findings.some((f) => f.rule === "PROD_PANIC_MACRO"));

    fs.mkdirSync(path.join(tmpDir, ".ohmyrust"));
    fs.writeFileSync(
      path.join(tmpDir, ".ohmyrust", "project.json"),
      JSON.stringify({
        waivers: [{ rule: "PROD_PANIC_MACRO", file: "src/lib.rs", reason: "intentional invariant demo" }],
      })
    );

    const after = runAudit({ cwd: tmpDir });
    assert.equal(after.status, "pass");
    assert.equal(after.waived_count, 1);
    assert.equal(after.score, 100);
  } finally {
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
});

test("scaffolded cli and lib Rust files pass rustfmt --check", () => {
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "ohmyrust-fmt-"));
  try {
    const cli = scaffoldProject({ kind: "cli", name: "fmt-cli", dir: tmpDir });
    const lib = scaffoldProject({ kind: "lib", name: "fmt-lib", dir: tmpDir });
    execFileSync("rustfmt", ["--check", path.join(cli.path, "src", "main.rs")]);
    execFileSync("rustfmt", ["--check", path.join(lib.path, "src", "lib.rs")]);
  } finally {
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
});

test("audit resets #[cfg(test)] scope after test block/use and ignores comments/strings", () => {
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "ohmyrust-cfgtest-"));
  try {
    fs.mkdirSync(path.join(tmpDir, "src"));
    fs.writeFileSync(
      path.join(tmpDir, "src", "lib.rs"),
      [
        "#[cfg(test)]",
        "use std::fmt::Debug;",
        "",
        "#[cfg(test)]",
        "mod tests {",
        "    fn ok() {",
        "        let _ = Some(1).unwrap();",
        "        let _ = vec![1].clone().clone().clone().clone().clone().clone().clone().clone();",
        "    }",
        "}",
        "",
        "pub fn safe_comment_and_string() -> &'static str {",
        '    let _s = "never call .unwrap() in prod"; // also .unwrap() in comment',
        '    "ok"',
        "}",
        "",
        "pub fn real_prod_bug_after_tests() -> usize {",
        "    Some(42).unwrap()",
        "}",
      ].join("\n")
    );

    const report = runAudit({ cwd: tmpDir });
    assert.equal(report.status, "fail");
    assert.equal(report.errors, 1);
    assert.equal(report.warnings, 0);
    assert.equal(report.findings[0].rule, "PROD_UNWRAP");
    assert.equal(report.findings[0].line, 18);
  } finally {
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
});

test("audit inspects workspace member Cargo.toml and --strict fails on warnings", () => {
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "ohmyrust-ws-audit-"));
  try {
    fs.writeFileSync(path.join(tmpDir, "Cargo.toml"), '[workspace]\nmembers = ["crates/sub"]\n');
    fs.mkdirSync(path.join(tmpDir, "crates", "sub", "src"), { recursive: true });
    fs.writeFileSync(
      path.join(tmpDir, "crates", "sub", "Cargo.toml"),
      '[package]\nname = "sub"\nversion = "0.1.0"\n[dependencies]\nrune = { git = "https://github.com/anomalyco/rune" }\n'
    );
    fs.writeFileSync(path.join(tmpDir, "crates", "sub", "src", "lib.rs"), "pub fn ok() -> u8 { 1 }\n");

    const normal = runAudit({ cwd: tmpDir, strict: false });
    assert.equal(normal.status, "warn");
    assert.equal(normal.exit_code, 0);
    assert.ok(normal.findings.some((f) => f.rule === "UNPINNED_GIT_DEP" && f.file === "crates/sub/Cargo.toml"));

    const strict = runAudit({ cwd: tmpDir, strict: true });
    assert.equal(strict.status, "fail");
    assert.equal(strict.exit_code, 2);
  } finally {
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
});

test("scaffold rejects path traversal and init rejects invalid linker/ci", () => {
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "ohmyrust-sec-"));
  try {
    const badName = scaffoldProject({ kind: "cli", name: "../escape", dir: tmpDir });
    assert.equal(badName.status, "error");
    assert.equal(badName.exit_code, 2);

    fs.writeFileSync(path.join(tmpDir, "Cargo.toml"), '[package]\nname = "x"\nversion = "0.1.0"\n');
    const badLinker = planInit({ cwd: tmpDir, linker: "invalid" });
    assert.equal(badLinker.status, "error");
    assert.equal(badLinker.exit_code, 2);

    const badCi = planInit({ cwd: tmpDir, ci: "gitlab" });
    assert.equal(badCi.status, "error");
    assert.equal(badCi.exit_code, 2);
  } finally {
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
});

test("gate passes end-to-end on a real zero-dep binary Rust crate (no doctest crash)", () => {
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "ohmyrust-e2e-"));
  try {
    const app = scaffoldProject({ kind: "rune-gui", name: "e2e-bin", dir: tmpDir });
    assert.equal(app.status, "ok");

    const report = runGate({ cwd: app.path });
    const hasDegraded = report.gates.some((g) => g.status === "degraded");
    assert.equal(report.status, hasDegraded ? "degraded" : "pass", JSON.stringify(report, null, 2));
    assert.equal(report.exit_code, 0);
    assert.equal(report.score, 100);
    assert.equal(report.gates.some((g) => g.name === "doctest"), false);

    if (hasDegraded) {
      const strictReport = runGate({ cwd: app.path, strict: true });
      assert.equal(strictReport.status, "degraded");
      assert.equal(strictReport.exit_code, 2);
    }
  } finally {
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
});

test("scaffold CLI accepts --cwd, and all templates pass rustfmt --check", () => {
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "ohmyrust-scaffolds-"));
  try {
    const out = execFileSync(
      process.execPath,
      ["skills/ohmyrust/scripts/scaffold.mjs", "service", "demo-svc", "--cwd", tmpDir, "--json"],
      { encoding: "utf8" }
    );
    const parsed = JSON.parse(out);
    assert.equal(parsed.status, "ok");
    assert.equal(parsed.path, path.join(tmpDir, "demo-svc"));

    const ws = scaffoldProject({ kind: "workspace", name: "demo-ws", dir: tmpDir });
    const gui = scaffoldProject({ kind: "rune-gui", name: "demo-gui", dir: tmpDir });
    execFileSync("rustfmt", ["--edition", "2024", "--check", path.join(parsed.path, "src", "main.rs")]);
    execFileSync("rustfmt", ["--edition", "2024", "--check", path.join(ws.path, "crates", "core", "src", "lib.rs")]);
    execFileSync("rustfmt", ["--edition", "2024", "--check", path.join(gui.path, "src", "main.rs")]);
  } finally {
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
});

test("audit handles block comments, char literals, raw strings, --exclude, and --list-rules", () => {
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "ohmyrust-audit-adv-"));
  try {
    fs.mkdirSync(path.join(tmpDir, "src"));
    fs.mkdirSync(path.join(tmpDir, "generated"));
    fs.writeFileSync(
      path.join(tmpDir, "src", "lib.rs"),
      [
        "/* nested /* block comment with .unwrap() and unsafe { */ still comment */",
        "pub fn char_and_raw() -> (char, &'static str) {",
        "    let q = '\"';",
        '    let raw = r#"fake .unwrap() and panic!("no")"#;',
        "    (q, raw)",
        "}",
      ].join("\n")
    );
    fs.writeFileSync(path.join(tmpDir, "generated", "gen.rs"), "pub fn g() { Some(1).unwrap(); }\n");

    const rep = runAudit({ cwd: tmpDir, exclude: ["generated"] });
    assert.equal(rep.status, "pass", JSON.stringify(rep.findings));
    assert.equal(rep.errors, 0);

    const rulesOut = execFileSync(
      process.execPath,
      ["skills/ohmyrust/scripts/audit.mjs", "--list-rules", "--json"],
      { encoding: "utf8" }
    );
    const rules = JSON.parse(rulesOut);
    assert.equal(rules.length, 12);
  } finally {
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
});

test("clean respects --min-mb threshold when --apply is set", () => {
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "ohmyrust-clean-min-"));
  try {
    fs.mkdirSync(path.join(tmpDir, "target"));
    fs.writeFileSync(path.join(tmpDir, "target", "blob.bin"), Buffer.alloc(1024 * 1024));
    const report = runClean({ cwd: tmpDir, apply: true, minMb: 500 });
    assert.equal(report.strategy, "skipped");
    assert.equal(report.threshold_mb, 500);
    assert.equal(report.exit_code, 0);
  } finally {
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
});

test("assets/ci.yml and justfile guard doctests for binary-only crates", () => {
  const ci = fs.readFileSync(path.join(SKILL_DIR, "assets", "ci.yml"), "utf8");
  const jf = fs.readFileSync(path.join(SKILL_DIR, "assets", "justfile"), "utf8");
  assert.match(ci, /src\/lib\.rs/);
  assert.match(jf, /src\/lib\.rs/);
});

test("init defaultTargetTriple handles linux, darwin, and win32 and audit handles br# raw strings", () => {
  assert.equal(defaultTargetTriple("linux", "x64"), "x86_64-unknown-linux-gnu");
  assert.equal(defaultTargetTriple("darwin", "arm64"), "aarch64-apple-darwin");
  assert.equal(defaultTargetTriple("win32", "x64"), "x86_64-pc-windows-msvc");

  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "ohmyrust-rawb-"));
  try {
    fs.mkdirSync(path.join(tmpDir, "src"));
    fs.writeFileSync(
      path.join(tmpDir, "src", "lib.rs"),
      'pub fn bytes() -> &\'static [u8] { br#"fake .unwrap() and panic!("no")"# }\n'
    );
    const rep = runAudit({ cwd: tmpDir });
    assert.equal(rep.status, "pass", JSON.stringify(rep.findings));
  } finally {
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
});

test("audit closes block comments even when a line inside starts with // and gate --strict fails on audit warnings", () => {
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "ohmyrust-tur4-"));
  try {
    fs.mkdirSync(path.join(tmpDir, "src"));
    fs.writeFileSync(path.join(tmpDir, "Cargo.toml"), '[package]\nname = "t4"\nversion = "0.1.0"\nedition = "2024"\n');
    fs.writeFileSync(
      path.join(tmpDir, "src", "main.rs"),
      [
        "/* start",
        "// close inside slash-slash line */",
        "fn main() {",
        "    let _ = Some(1).unwrap();",
        "}",
      ].join("\n")
    );

    const rep = runAudit({ cwd: tmpDir });
    assert.equal(rep.errors, 1);
    assert.equal(rep.findings[0].rule, "PROD_UNWRAP");

    fs.writeFileSync(
      path.join(tmpDir, "src", "main.rs"),
      "fn helper(_flag: bool) {}\nfn main() { helper(true); }\n"
    );
    const gateStrict = runGate({ cwd: tmpDir, strict: true });
    assert.equal(gateStrict.exit_code, 2);
    assert.equal(gateStrict.gates[0].name, "static_audit");
    assert.equal(gateStrict.gates[0].status, "fail");
  } finally {
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
});

test("ohmyrust.mjs --version works and audit flags unsafe impl and rename silent drops", () => {
  const ver = execFileSync(process.execPath, ["skills/ohmyrust/scripts/ohmyrust.mjs", "--version"], {
    encoding: "utf8",
  });
  assert.match(ver, /^ohmyrust v\d+\.\d+\.\d+/);

  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "ohmyrust-unsafe-impl-"));
  try {
    fs.mkdirSync(path.join(tmpDir, "src"));
    fs.writeFileSync(
      path.join(tmpDir, "src", "lib.rs"),
      [
        "pub struct Handle(*mut u8);",
        "unsafe impl Send for Handle {}",
        "pub fn mv() {",
        '    let _ = std::fs::rename("a", "b");',
        "}",
      ].join("\n")
    );
    const rep = runAudit({ cwd: tmpDir });
    assert.equal(rep.errors, 2);
    assert.ok(rep.findings.some((f) => f.rule === "UNDOCUMENTED_UNSAFE" && f.line === 2));
    assert.ok(rep.findings.some((f) => f.rule === "SILENT_ERROR_DROP" && f.line === 4));
  } finally {
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
});
