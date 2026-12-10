# oxiuml audit scope-precision validation

The sample checkout was audited read-only at `C:\Users\leuho\AppData\Local\Temp\claude\329b3ac328eb3c0d\014f3c60-abe6-4700-aa2c-e166c3f7e6a7\scratchpad\src\oxiuml` with `ohmyrust audit --cwd <oxiuml> --json`. The before run used the pre-implementation audit behavior (equivalent to main; its counts match the supplied main report). The after run used the feature-branch binary built with `cargo +stable-x86_64-pc-windows-gnu build --bin ohmyrust` and `CARGO_TARGET_DIR=C:\Users\leuho\.cargo-target\wt-scope`.

## Overall result

| Metric | Before | After |
|---|---:|---:|
| Files scanned | 147 | 147 |
| Lines scanned | 29,557 | 29,557 |
| Production lines scanned | not reported | 20,523 |
| Findings | 103 | 81 |
| Errors | 26 | 4 |
| Warnings | 77 | 77 |
| Score | 0 | 0 |
| Density (production errors + warnings / production KLOC) | not reported | 3.6 |
| Exit code | 2 | 2 |

The score remains zero by design: the backward-compatible formula is `max(0, 100 - errors*15 - warnings*5)`, and the 77 warnings alone exceed the 100-point budget.

## Findings by rule

Zero-count rules are included to make the before/after inventory explicit.

| Rule | Before | After | Delta |
|---|---:|---:|---:|
| `PROD_UNWRAP` | 19 | 0 | -19 |
| `UNDOCUMENTED_UNSAFE` | 1 | 1 | 0 |
| `ALLOW_WITHOUT_REASON` | 26 | 26 | 0 |
| `DBG_OR_TODO` | 0 | 0 | 0 |
| `PROD_PANIC_MACRO` | 3 | 2 | -1 |
| `RAW_BOOL_PARAM` | 44 | 44 | 0 |
| `BOX_DYN_ERROR_API` | 0 | 0 | 0 |
| `BLOCKING_IN_ASYNC_FILE` | 0 | 0 | 0 |
| `SILENT_ERROR_DROP` | 1 | 1 | 0 |
| `CLONE_DENSITY` | 5 | 5 | 0 |
| `UNPINNED_GIT_DEP` | 0 | 0 | 0 |
| `TOKIO_FULL_IN_LIB` | 0 | 0 | 0 |
| `MUTEX_ACROSS_AWAIT` | 0 | 0 | 0 |
| `WILDCARD_DEP_VERSION` | 0 | 0 | 0 |
| `PRINTLN_IN_LIB` | 0 | 0 | 0 |
| `LARGE_FILE_LOC` | 0 | 0 | 0 |
| `TRANSMUTE_USAGE` | 0 | 0 | 0 |
| `HARDCODED_SECRET` | 0 | 0 | 0 |
| `UNBOUNDED_CHANNEL` | 2 | 2 | 0 |
| `OPENSSL_SYS_DEP` | 0 | 0 | 0 |
| `BROAD_ALLOW_SUPPRESSION` | 2 | 0 | -2 |
| `TRIVIAL_WAIVER_REASON` | 0 | 0 | 0 |
| `WEAK_SAFETY_COMMENT` | 0 | 0 | 0 |
| `OVERFLOW_CHECKS_DISABLED` | 0 | 0 | 0 |

## Findings by scope

The old JSON had no scope fields. Its before buckets below were derived from the finding paths with the new path classifier, so this compares equivalent findings, not a field emitted by the old binary.

| Scope | Before (derived) | After |
|---|---:|---:|
| `production` | 74 | 74 |
| `test` | 10 | 7 |
| `bench` | 18 | 0 |
| `example` | 0 | 0 |
| `build-script` | 1 | 0 |
| **Total** | **103** | **81** |

## Delta explanation

- Of the 28 original test/bench findings, all are out of the production bucket: all 18 benchmark findings (17 `PROD_UNWRAP`, one `PROD_PANIC_MACRO`) are now excluded by scope; the test-helper `svg_tests.rs` `PROD_UNWRAP` is also excluded. The 7 test-scope `ALLOW_WITHOUT_REASON` findings remain warnings by policy, visible but not errors. The other two test findings were false-positive `BROAD_ALLOW_SUPPRESSION` reports for `#![allow(clippy::many_single_char_names)]`; group-aware detection now recognizes these as specific lints and no longer emits them.
- The separate `build.rs` `PROD_UNWRAP` finding is removed by the deliberate build-script exception: an `expect`/panic there fails the build loudly at build time rather than at a user's runtime. Build scripts remain eligible for other production-like code-quality rules.
- The 74 production findings are unchanged: 44 `RAW_BOOL_PARAM`, 26 missing-reason warnings (19 production + 7 test), five `CLONE_DENSITY`, two production panics, two unbounded channels, one silent error drop, and one undocumented unsafe block. Thus the error count falls to four (`PROD_PANIC_MACRO`×2, `SILENT_ERROR_DROP`, `UNDOCUMENTED_UNSAFE`) while warning count is unchanged.

The production-density denominator is 20,523 path-production source lines; total scanned lines remain 29,557. The difference consists of non-production paths and in-file `#[cfg(test)]`/test-item regions excluded from the production denominator.
