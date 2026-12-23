# Review instructions

Reviewers read this file from the base branch, never from the pull request under review.

## What Important means here

- A wrong cost, price, margin or stock figure: a formula that differs from the [specification](docs/SPECIFICATION.md),
  money in floating point, a rounding during a calculation, or a lost unit conversion.
- A business rule that only the web app or a route handler enforces.
- A panic, lost or corrupted data, a destructive migration, a multi-step change outside a transaction, reads that
  must agree outside one snapshot, or input accepted without validation.
- An API change without the regenerated `openapi.json` and `schema.d.ts`.
- An unmet acceptance criterion from the issue, or evidence that doesn't show the requested behavior.
- For docs and agent instructions: they lie or contradict another rule. For CI and config: a check is skipped,
  weakened or misrouted.
- An API's shape: an operation every kind of record can have that is not part of the generic repository
  operations, with a default where most kinds share it; or a public name for a domain concept that is not its term
  in the domain, or that names its mechanism instead of what it does.
- Documentation that names the current users or callers of what it documents instead of its contract, such as a
  generic error variant that lists the kinds raising it today.
- Code the PR adds that breaks a convention of the area it touches, [Rust](crates/AGENTS.md#conventions) or
  [web](web/AGENTS.md#conventions), reported once per convention with every place.

Other style and naming are Nit at most. For a defect, explain the effect on callers or behavior. For a
convention violation, cite the rule and any observed effect.

## Always check

- Apply the [shared design check](AGENTS.md#principles) to the change.
- A behavior change comes with a test that fails without it, and a bug fix addresses the root cause with a
  regression test. Docs, configuration and purely visual changes are exempt.
- For a feature or a fix, the Verification section names the revision it tested, which is the latest one or is
  marked stale. A visual or interaction change links the evidence artifact recorded for that revision; a
  calculation gives its measured examples in text.
- The principles of the [repository](AGENTS.md#principles) and of the area it touches,
  [Rust](crates/AGENTS.md#principles) or [web](web/AGENTS.md#conventions): rules on the server, units in types,
  exact storage, transactions.
- A screen matches its section of the specification and the maintainer’s latest decisions.
- For a screen change, open the [approved reference](docs/screens/README.md) and the matching evidence for the
  reviewed commit. Independently compare the affected defaults, layout, actions and navigation on desktop and
  narrow screens, including focus and return state where relevant. Check differences against later decisions.
  Report a missing comparison or an unapproved departure introduced by the change as Important. Use the
  agreed specification and shared conventions where no mockup exists. Distinguish pre-existing differences.
- Documentation follows the [repository's rule](AGENTS.md#principles): a comment that describes its implementation
  or the issue that produced it, instead of the caller's contract, is a Nit.

## Keep it quiet

- Report at most three Nits. Skip `Cargo.lock`, `pnpm-lock.yaml` and generated API files.
- Don't report what CI already enforces: formatting, lint warnings, type errors and failing tests.
- Behavior claims need a file and line, and say whether they are confirmed or a hypothesis.
- Tag problems the PR didn't introduce as Pre-existing; they don't block it.
- Name the class of a bug so the author fixes every instance. Never repeat a finding already posted.
- Start the summary with the count of findings by tag, and say plainly when there is nothing to fix.
