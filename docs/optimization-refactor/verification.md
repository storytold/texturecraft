# Verify and report an optimization pass

## Establish a baseline

Pin the starting revision and capture the expected behavior before changing shared code. Select representative operations and inputs from the target project. Describe the starting state, what counts as success, and the point at which the caller can use the result. If more work continues afterward, define the completion point too.

Choose measures of latency, throughput or resource use according to the question under investigation. Record the build configuration, input, environment and resource limits that influence those measurements. Establish acceptable output differences from the project's contracts. Use an independent reference for intentional behavior corrections.

## Compare changes

Exercise the normal entry point on the baseline and candidate under matched conditions. Confirm the implementation that actually ran and the result produced by that run. Vary the input size, operating state or contention when those factors could change the conclusion. For changes affecting resource lifetime, observe both peak use and what remains after outstanding work drains.

Repeat and alternate comparable runs enough to distinguish an effect from ordinary variation. Report the spread alongside the result. Check affected fallback paths, compatibility and failure behavior. Calibrate any routing decision on the relevant environments and record where the evidence runs out.

Compare an individual change with its predecessor when attributing its effect. Compare the integrated refactor with the original baseline to determine what users gained or lost overall.

## Hand off the evidence

Report measured outcomes in a table. Choose the units and columns the project needs. Keep regressions, trade-offs and inconclusive results alongside gains.

| Workload and conditions | Metric and unit | Baseline | Candidate | Change | Correctness evidence |
| --- | --- | ---: | ---: | ---: | --- |
| | | | | | |

For each material claim, give another contributor the revisions, input or reproduction instructions, commands, measurement boundary, sample count and variation. Record which supported environments were exercised and what remains unverified elsewhere.

Account for every subsystem in the original inventory. Point to the changes and their evidence, explain why reviewed code was retained, and identify open findings and who owns the next step. [Planning and coverage](optimization-pass.md#build-the-plan-from-the-repository)
