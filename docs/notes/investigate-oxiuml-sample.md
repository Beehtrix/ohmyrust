# Investigate and prescribe on Oxiuml (trimmed CLI output)

Ran against a scratch copy of Oxiuml at `9a6798d115c63791820ae63a3d6361ca5f9d04a0`. No source was edited and no Cargo verification was run. These counts use the pre-scope-refactor audit in `feat/investigate-core`, not the later audit-precision branch.

```sh
ohmyrust investigate --cwd SCRATCH --scope all --save --json
ohmyrust investigate --cwd SCRATCH --scope production --json
ohmyrust prescribe --cwd SCRATCH --case 4d335aec22114b97 --json
ohmyrust prescribe --cwd SCRATCH --case 4d335aec22114b97 --diagnoses DIAGNOSIS.json --json
```

`investigate` exited 0 despite the audit's 26 errors and 77 warnings (score 0, waived 0, 147 Rust files scanned). The 103 findings grouped into **102 cases**: 74 production, 17 bench, 10 test, and one build script. `--scope production` returned the 74 production cases without changing the audit totals. The saved snapshot was written only to the scratch copy.

## `investigate` — selected case fields, one of five context lines shown

```json
{
  "case_id": "4d335aec22114b97",
  "finding": {
    "rule_id": "UNBOUNDED_CHANNEL",
    "severity": "warn",
    "scope": "production",
    "location": {"file": "crates/oxiuml/src/app/worker.rs", "start_line": 30, "end_line": 30},
    "source_hash": "ee960d5fad5fd58a",
    "evidence": [{"file": "crates/oxiuml/src/app/worker.rs", "line": 30, "excerpt": "        let (sender, requests) = mpsc::channel();"}]
  },
  "diagnosis": {
    "status": "unreviewed",
    "questions": ["What do producers do under burst load, and what limits retained work when the consumer stalls?"],
    "counterevidence_hints": ["Debouncing can limit typical throughput; check whether stale work is discarded before enqueue or only after processing."],
    "review_required": true
  }
}
```

## `prescribe` — diagnostic interpretation and remedy (selected fields)

The deterministic prescription ranked **54** before importing the advisory diagnosis and **59** after it. The original finding and `unreviewed` skeleton were unchanged. No verification step listed below ran.

```json
{
  "case_id": "4d335aec22114b97",
  "agent_suggestions": {
    "diagnosis": {
      "status": "confirmed",
      "confidence": 0.82,
      "risk": "Obsolete parse requests can accumulate when production outpaces consumption.",
      "evidence_refs": ["finding.evidence[2]", "crates/oxiuml/src/app/worker.rs:29-54", "crates/oxiuml/src/app/document.rs:114-149"],
      "counterevidence": ["Debouncing limits ordinary request rate; actual memory and latency impact was not measured."]
    }
  },
  "prescriptions": [{
    "id": "bound-queue-growth",
    "summary": "Add backpressure or coalesce obsolete work and bound retained data.",
    "alternatives": ["Use a bounded queue with an explicit full policy and fairness checks."],
    "risk_reduction": 4,
    "effort": 2,
    "priority": 59,
    "reversible": true,
    "apply_mode": "agent_patch_review",
    "verification": ["fmt", "clippy", "test", "audit_rule_cleared", "gate"],
    "acceptance_criterion": "Use a slow consumer and bursty producers; assert memory bounds, fairness and the documented full policy."
  }]
}
```

| Finding / evidence | 처방 (proposed) | 검증 방법 (not run) |
|---|---|---|
| `4d335aec22114b97` — worker takes each request and parses it before the document checks result generations. The debounce can limit ordinary rates, but not queued work during an extended stall. | Consider retaining only the newest pending request per document and waking a single worker; define fairness across tabs and handling for closed documents. | With a fake slow parser, send A1, then A2 and A3, plus B1: A2 is skipped, B1 makes progress, retained requests stay bounded, and no closed tab receives stale results. Measure frame latency separately. |

The lexical audit found the channel declaration, not the actual queue behavior, fairness properties, or UI cost. The table adds the source interpretation and a behavioral verification criterion; it is not a runtime result.
