# Strict locked acceptance receipts

Prepare fresh artifacts with the guarded adapter from the exact candidate source. Pass a new output directory for each invocation.

```sh
python3 -B tests/prepare_locked_artifacts.py /absolute/prepared
python3 -B tests/run_locked_acceptance.py /absolute/prepared /absolute/receipt
```

The runner verifies the 28 original and 10 Step 1 supplemental pins, plus the frozen three-mode supplement, before and after execution. It records every executed suite, the raw child exit, test count and skip count. A failed child, timeout, missing test count, skip or changed artifact blocks acceptance. The immutable Step 1 audit driver is verified as a pin. Its hardcoded Step 1 executable and commit are specific to that checkpoint. The M8 wrapper runs its pinned runtime and test inputs directly on the selected artifacts. The performance gate is measured separately with raw trials.

To run legacy Python suites against an exact optimized candidate, add `--release /absolute/veyl --release-sha256 SHA256`. Locked Rust suites and the audit-chain hook retain their guarded, receipt-bound fixtures.

## Proposed owner-side patch

Apply this change to the historical standalone reporting adapter that finishes with the two lines shown below. The main independent `harness/acceptance.py` already propagates a suite error. This patch addresses the separate zero-exit reporting adapter and leaves all independent pins and test files intact. Review and adoption belong to the independent harness owner.

```diff
@@
 verify()
+failed = False
 print("28 LOCKED PINS INTACT; historical three-mode supplemental",before,flush=True)
@@
         print(f"{code} {name}",flush=True)
+        failed = failed or code != 0
 verify()
 print("28 LOCKED PINS STILL INTACT",flush=True)
+sys.exit(1 if failed else 0)
```

The candidate runner can be used in place of that adapter when the owner wants structured per-suite receipts and supplemental pin verification.
