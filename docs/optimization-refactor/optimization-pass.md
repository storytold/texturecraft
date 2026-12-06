# Project-wide optimization and refactor pass

Review the entire codebase for performance, resource use, correctness and maintainability. Every subsystem gets a review, including infrequently used code and paths that existing benchmarks never exercise.

1. **Map the project.** Inventory subsystems, tests, tooling, supported entry points, platform-specific paths and shared dependencies. Trace how data and work cross subsystem boundaries. Record the behavior, compatibility, accessibility and architectural requirements that apply.
2. **Establish a project baseline.** Pin the starting revision. Cover the major workflows, input sizes and operating conditions, including the shipped configuration with its assets and resource limits. Capture reference outputs, time to usable output and full completion, throughput and relevant CPU, GPU and memory measurements. Confirm which paths each workload actually exercises.
3. **Audit every subsystem.** Look for unnecessary or repeated work, poor scaling, allocation and copy costs, excessive peak or retained memory, I/O, contention and missed cache reuse. Exercise failure, cancellation and retry. After repeated use, let pending work drain and check that live memory settles at the expected level and late results cannot overwrite newer state. Inspect code outside the measured paths and add a focused measurement when a suspected cost needs evidence.
4. **Refactor the findings.** Use impact to order the work. Apply the project's current style and testing standards across the codebase. Verify callers before removing dead or duplicate code. Fix defects, fill gaps in behavioral tests and preserve coverage when consolidating implementations. Work within the existing framework and dependency constraints. Document improvements that belong in a shared dependency.
5. **Optimize measured bottlenecks.** Reduce avoidable work and data movement first. Where applicable, evaluate CPU vectorization, threading and GPU parallelism. Compare supported execution paths across work sizes and cold or warm states, including setup, transfer and synchronization. Preserve fallback behavior. Document which measured crossovers guide runtime decisions and what the caller knows when choosing a path.

## Exercise cache lifetimes

Review existing caches and opportunities to reuse expensive results. Measure cold builds, warm hits and rebuilds after a dependency changes. Verify that unrelated changes preserve valid entries and cached results agree with fresh computation. Where recomputation is available, compare a representative sequence with and without reuse. Include misses, eviction, retained memory and reuse across runs where applicable.

## Record results

Verify each change against its predecessor with repeated runs under matched conditions. Treat a gain as established when it exceeds run-to-run variation and quantify any cost on other affected workloads. Check whether suspected defects also occur on the baseline. Verify intentional output changes against an independent reference. Rerun the baseline workloads and behavioral checks on the integrated refactor. Report gains, regressions and inconclusive results against the original revision, with the tested versions, environment, replay steps, sample counts, spread and output checks.

| Workload | Starting conditions | Metric and unit | Baseline | Candidate | Change |
| --- | --- | --- | ---: | ---: | ---: |
| | | | | | |

For each subsystem, point to the code inspected, test or replay supporting the review, including areas with no finding. Record which fixes were verified on each affected target, which checks failed or skipped the affected path, and why any findings remain open.
