# Streamlined delivery with durable evidence

- Date: 2026-10-27
- Authority: director approval to implement a less bureaucratic process while
  preserving quality; amendments may follow from experience.
- Owner and implementation evidence: `docs/tasks/WORKFLOW.md`.

## Decision

Use the owning task leaf as the single change record. Generate the book's recent
changes from its behavior, acceptance evidence and limits. Keep the small resume
pointer and frontier; change other live documents only when their facts change.
Do not migrate or rewrite historical evidence.

Existing book claims must stay truthful in the implementation commit. Expanded
narrative and examples may follow in a live documentation leaf, visible in the
generated view. Finish prose in a bounded batch before qualification or push.

Use meaningful focused checks for ordinary coherent slices. Run affected
checker controls locally and reserve broader unchanged instrument self-tests,
history scans and full suites for the full checkpoint before push. Preserve
staged safety checks and use conservative fallbacks for unknown dependencies.
Only reuse successful check evidence when actual inputs, command and relevant
runtime context match; never infer native/VM qualification from a cache hit.

## Consequences

`COMMIT.md` owns the operative procedure. `WORKFLOW.1` owns record/projection
behavior; `WORKFLOW.2` owns the gate schedule and evidence-reuse implementation.
Gate timings are evidence for later adjustments; no speedup is claimed in
advance. Full local CI before push and consumption of remote results remain.

This follows established ideas of self-contained changes with their usage
([Google engineering practices](https://google.github.io/eng-practices/review/developer/small-cls.html))
and input-keyed reuse ([Bazel's caching design](https://bazel.build/remote/caching)).
Those references inform the design; they do not establish this implementation's
correctness or measured performance.
