pub const CLIPPY_TOML: &str = include_str!("../skills/ohmyrust/assets/clippy.toml");
pub const DENY_TOML: &str = include_str!("../skills/ohmyrust/assets/deny.toml");
pub const JUSTFILE: &str = include_str!("../skills/ohmyrust/assets/justfile");
pub const LINTS_TOML: &str = include_str!("../skills/ohmyrust/assets/lints.toml");
pub const CI_YML: &str = include_str!("../skills/ohmyrust/assets/ci.yml");

pub const SKILL_MD: &str = include_str!("../skills/ohmyrust/SKILL.md");
pub const OPENAI_YAML: &str = include_str!("../skills/ohmyrust/agents/openai.yaml");

pub const REF_AGENT_PITFALLS: &str =
    include_str!("../skills/ohmyrust/references/agent-pitfalls.md");
pub const REF_BUILD_AND_CACHE: &str =
    include_str!("../skills/ohmyrust/references/build-and-cache.md");
pub const REF_CRATE_STACK: &str = include_str!("../skills/ohmyrust/references/crate-stack.md");
pub const REF_FAST_ITERATION: &str =
    include_str!("../skills/ohmyrust/references/fast-iteration.md");
pub const REF_IDIOMATIC_AND_LINTS: &str =
    include_str!("../skills/ohmyrust/references/idiomatic-and-lints.md");
pub const REF_INVESTIGATE_PRESCRIBE: &str =
    include_str!("../skills/ohmyrust/references/investigate-prescribe.md");
pub const REF_PORTING_TO_RUST: &str =
    include_str!("../skills/ohmyrust/references/porting-to-rust.md");
pub const REF_PROJECT_TEMPLATES: &str =
    include_str!("../skills/ohmyrust/references/project-templates.md");

/// All files belonging to the `ohmyrust` skill bundle for `ohmyrust install`.
pub const SKILL_BUNDLE: &[(&str, &str)] = &[
    ("SKILL.md", SKILL_MD),
    ("agents/openai.yaml", OPENAI_YAML),
    ("assets/ci.yml", CI_YML),
    ("assets/clippy.toml", CLIPPY_TOML),
    ("assets/deny.toml", DENY_TOML),
    ("assets/justfile", JUSTFILE),
    ("assets/lints.toml", LINTS_TOML),
    ("references/agent-pitfalls.md", REF_AGENT_PITFALLS),
    ("references/build-and-cache.md", REF_BUILD_AND_CACHE),
    ("references/crate-stack.md", REF_CRATE_STACK),
    ("references/fast-iteration.md", REF_FAST_ITERATION),
    ("references/idiomatic-and-lints.md", REF_IDIOMATIC_AND_LINTS),
    (
        "references/investigate-prescribe.md",
        REF_INVESTIGATE_PRESCRIBE,
    ),
    ("references/porting-to-rust.md", REF_PORTING_TO_RUST),
    ("references/project-templates.md", REF_PROJECT_TEMPLATES),
];
