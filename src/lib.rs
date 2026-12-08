pub mod assets;
pub mod audit;
pub mod audit_cli;
pub mod audit_strip;
pub mod clean;
pub mod cli;
pub mod doctor;
pub mod fix;
pub mod fs_util;
pub mod gate;
pub mod init;
pub mod install;
pub mod json;
pub mod port;
pub mod scaffold;
pub mod waive;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn help_text() -> &'static str {
    "ohmyrust — Rust AI-agent CLI toolkit (pure Rust, zero dependencies)\n\n\
     Usage: ohmyrust <command> [options]\n\n\
     Commands:\n  \
       install [--project [dir]] [--target <name>] [--all]   Install embedded skill bundle\n  \
       new <cli|lib|service|workspace|rune-gui> <name>       Scaffold a lint-clean Rust project\n  \
       doctor [--cwd <dir>] [--json]                         Audit toolchain, wrappers, and Cargo.toml\n  \
       init [--cwd <dir>] [--apply] [--linker mold]          Scaffold clippy.toml, [lints], deny.toml, CI\n  \
       audit [--cwd <dir>] [--strict] [--format github]      Zero-compile 18-rule static scan (--list-rules)\n  \
       waive <RULE_ID> --reason \"...\" [--file <path>]        Record a justified rule waiver in .ohmyrust/project.json\n  \
       fix [--cwd <dir>] [--apply] [--json]                  Apply safe configs, rustfmt, clippy --fix, and re-audit\n  \
       port [--cwd <dir>] [--json]                           Analyze non-Rust repo and recommend porting strategy\n  \
       clean [--cwd <dir>] [--apply] [--min-mb N]            Measure and compact ./target via cargo-gc/steward\n  \
       gate [--cwd <dir>] [--strict] [--skip s1,s2]          Run audit + fmt + clippy + test + deny + machete\n\n\
     Options:\n  \
       -h, --help       Show this help message\n  \
       -v, --version    Show version"
}
