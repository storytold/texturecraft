# Project-wide optimization workflow

Copy this folder into the repository being reviewed. The performing agent develops the plan from that project's users, code, operating constraints and engineering standards. Keep the project-specific plan, discoveries and results in a separate folder chosen for that repository.

1. Map the project, look for deficiencies throughout the codebase, and choose the scope and order of individual changes. [Plan and carry out the pass](optimization-pass.md)
2. Establish what a correct result looks like, measure the changes, and leave evidence another contributor can reproduce. [Verify and report results](verification.md)

## Prompt for the performing agent

> Use this workflow for a project-wide optimization refactor. Inspect the repository and devise a plan specific to it. Choose the workstreams, workloads, tools, metrics and decision criteria yourself. Cover the whole project, preserve supported behavior and prioritize changes using evidence. Deliver the plan or carry it through implementation and verification as requested in the brief.

## Prompt for an independent reviewer

> Review the pass against its stated baseline and the target project's requirements. Check the subsystem coverage, replay the material claims in your environment, and report regressions, unsupported conclusions and gaps. Identify the revisions, conditions and evidence behind each finding.
