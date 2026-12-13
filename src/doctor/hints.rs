//! Platform-aware install hints for tools probed by `ohmyrust doctor`.

pub(super) const KEY_HINT_TOOLS: &[&str] = &[
    "cargo_nextest",
    "cargo_deny",
    "cargo_audit",
    "cargo_machete",
    "sccache",
    "mold",
    "lld",
    "just",
    "bacon",
];

pub(super) fn install_hint(tool: &str) -> Option<&'static str> {
    install_hint_for_os(tool, std::env::consts::OS)
}

pub(super) fn install_hint_for_os(tool: &str, os: &str) -> Option<&'static str> {
    match tool {
        "rustc" | "cargo" => Some("Install via rustup: https://rustup.rs"),
        "clippy" => Some("rustup component add clippy"),
        "rustfmt" => Some("rustup component add rustfmt"),
        "cargo_nextest" => Some("cargo binstall cargo-nextest (or: cargo install cargo-nextest)"),
        "cargo_deny" => Some("cargo binstall cargo-deny (or: cargo install cargo-deny)"),
        "cargo_audit" => Some("cargo binstall cargo-audit (or: cargo install cargo-audit)"),
        "cargo_machete" => Some("cargo binstall cargo-machete (or: cargo install cargo-machete)"),
        "cargo_llvm_cov" => {
            Some("cargo binstall cargo-llvm-cov (or: cargo install cargo-llvm-cov)")
        }
        "cargo_mutants" => Some("cargo binstall cargo-mutants (or: cargo install cargo-mutants)"),
        "cargo_semver_checks" => {
            Some("cargo binstall cargo-semver-checks (or: cargo install cargo-semver-checks)")
        }
        "cargo_careful" => Some("cargo install cargo-careful"),
        "cargo_kani" => Some("cargo install --locked kani-verifier && cargo kani setup"),
        "cargo_geiger" => Some("cargo install cargo-geiger"),
        "cargo_vet" => Some("cargo install cargo-vet"),
        "cargo_miri" => Some("rustup +nightly component add miri"),
        "cargo_anneal" => Some("cargo install cargo-anneal"),
        "sccache" => match os {
            "macos" => Some("brew install sccache (or: cargo binstall sccache)"),
            "windows" => Some("winget install Mozilla.sccache (or: cargo binstall sccache)"),
            _ => Some("cargo binstall sccache (or: sudo apt install sccache)"),
        },
        "mold" => match os {
            "macos" => Some("mold is Linux-only; use lld instead (brew install llvm)"),
            "windows" => {
                Some("mold is Linux-only; use lld-link instead (winget install LLVM.LLVM)")
            }
            _ => Some("sudo apt install mold (or: pacman -S mold / dnf install mold)"),
        },
        "lld" => match os {
            "macos" => Some("brew install llvm"),
            "windows" => Some("winget install LLVM.LLVM"),
            _ => Some("sudo apt install lld (or: pacman -S lld / dnf install lld)"),
        },
        "kache" => Some("cargo install kache"),
        "cargo_gc" => Some("cargo install cargo-gc"),
        "cargo_steward" => Some("cargo install cargo-steward"),
        "cargo_hakari" => Some("cargo binstall cargo-hakari (or: cargo install cargo-hakari)"),
        "bacon" => Some("cargo binstall bacon (or: cargo install bacon)"),
        "just" => match os {
            "macos" => Some("brew install just (or: cargo binstall just)"),
            "windows" => Some("winget install Casey.Just (or: cargo binstall just)"),
            _ => Some("cargo binstall just (or: sudo apt install just)"),
        },
        "rust_analyzer" => Some("rustup component add rust-analyzer"),
        "blaze" => Some("cargo install blaze-rs"),
        "relax" => Some("cargo install relax"),
        "fast_anything" => Some("cargo install fast-anything"),
        "rust_anything" => Some("cargo install rust-anything"),
        _ => None,
    }
}

pub(super) fn missing_hint_lines(
    core: &[(&'static str, super::ToolStatus)],
    tooling: &[(&'static str, Vec<(&'static str, super::ToolStatus)>)],
) -> Vec<String> {
    let mut lines = Vec::new();
    for (name, info) in core {
        if !info.installed
            && let Some(hint) = install_hint(name)
        {
            lines.push(format!("  + {name}: {hint}"));
        }
    }
    for (_, tools) in tooling {
        for (name, info) in tools {
            if !info.installed
                && KEY_HINT_TOOLS.contains(name)
                && let Some(hint) = install_hint(name)
            {
                lines.push(format!("  + {name}: {hint}"));
            }
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::install_hint_for_os;

    #[test]
    fn platform_hints_differ_for_linkers_and_sccache() {
        assert!(
            install_hint_for_os("mold", "linux")
                .expect("linux mold")
                .contains("apt install mold")
        );
        assert!(
            install_hint_for_os("mold", "macos")
                .expect("macos mold")
                .contains("Linux-only")
        );
        assert!(
            install_hint_for_os("lld", "windows")
                .expect("windows lld")
                .contains("winget")
        );
        assert!(
            install_hint_for_os("sccache", "macos")
                .expect("macos sccache")
                .contains("brew install sccache")
        );
        assert!(
            install_hint_for_os("cargo_nextest", "linux")
                .expect("nextest")
                .contains("cargo binstall cargo-nextest")
        );
    }
}
