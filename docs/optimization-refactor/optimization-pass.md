# Plan and carry out a project-wide optimization pass

## Build the plan from the repository

Identify what people depend on the project to do. Trace its supported entry points through the subsystems, dependencies and platform-specific paths that perform the work. Include infrequently used code and areas that existing benchmarks omit. Record the behavior, compatibility commitments, architecture, dependency constraints, and style and testing standards that apply.

Use that inventory to define the workstreams. For each area, identify the question worth investigating, the code or behavior that prompted it, and what evidence would change the decision. Choose workloads, tools, priorities and acceptance criteria that fit the project. Keep track of what has been inspected so an unmeasured subsystem stays visible. Revise the plan as findings change the priorities.

## Find deficiencies across the project

Choose the questions that apply to each subsystem and add any the inventory reveals. Follow costs across subsystem boundaries to find where the work originates and where users experience it.

| Area | What to investigate |
| --- | --- |
| Work and scaling | How does cost grow with useful work, unrelated data and load? What is repeated, done eagerly, or still running when idle? Would a simpler algorithm or data representation avoid that work? |
| Memory and resource lifetime | Where do allocation, copying, locality and data movement dominate? What overlaps at peak use, what should stay resident, and what remains after completion, cancellation or replacement? |
| I/O and responsiveness | Where do reads, writes, round trips, queues or synchronization delay useful output or full completion? How does competing background work affect the caller? |
| Concurrency and execution paths | Where is work independent, and where do coordination or bandwidth limit it? Where relevant, evaluate parallelism, CPU vectorization or GPU execution against the existing path, including startup, transfers and synchronization. |
| Correctness and maintainability | Which paths duplicate work or behavior, carry unused code, or diverge from current style and test standards? Which failures, retries or changes of ownership could produce incorrect results? |

## Exercise cache lifetimes

Look for expensive results that can be reused and inspect the caches already present. Determine what identifies a valid entry, when it becomes stale and who owns its storage. Compare the cost of building, finding, retaining and invalidating results with recomputation under representative use. Check that unrelated changes preserve valid results, relevant changes invalidate them, and reuse agrees with fresh computation. Where eviction or reuse across restarts matters, verify what was actually evicted or restored.

## Prioritize and carry out changes

Rank findings by their effect on users and resource use, the strength of the evidence, and the cost and risk of changing the code. Establish a baseline before changing an affected path. Prefer the simplest change that addresses the cause. If a shared dependency owns the bottleneck, record the evidence and the proposed upstream work. [Verification method](verification.md)

Apply the project's style and testing standards across the reviewed code. Before removing or consolidating implementations, trace their callers, including conditional and indirect uses. Preserve ordering, errors, ownership and observable output. Review tests for gaps and duplication, and identify the surviving behavioral coverage before consolidating them.

When multiple execution paths are viable, measure where each wins under conditions the caller can observe before choosing. Include setup and fallback costs. Record the range and uncertainty of any crossover, then verify the decision through the real entry point. Reassess the remaining work after each material change.
