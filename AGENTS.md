# Working on cubrid-sql-lint

## Pull request preparation and writing

- Before starting, verify the repository's current default branch (`main`), the owning issue/assignee, and existing open or recently merged PRs. Keep one coherent, independently reviewable change; coordinate overlap instead of duplicating work or rewriting a contributor's branch.
- Open ready PRs against the current default branch. A maintainer-approved release/backport or other integration branch is an explicit, documented exception. If work depends on an unmerged PR, keep it local or draft, name the prerequisite, and rebuild/rebase on the updated target after it merges (including squash merges); check the actual diff and rerun applicable final-head checks before requesting review.
- Follow this repository's existing PR title convention. Describe the concrete behavior or outcome in plain English, not a vague update, internal task ID, unexplained acronym, or agent narration.
- Write a concise, self-contained body: problem and before/after behavior, why the approach is needed, focused changes and non-goals, related issue/acceptance criteria and dependencies, and user-facing compatibility/risk when relevant. Use a closing keyword only when the change actually completes its linked issue.
- Report commands actually run, observed results (including failures/skips), applicable versions and final-head CI links; identify unrun checks and remaining limitations. Distinguish offline/mock checks from real system evidence. Never invent test, review, or approval results, or mark pending work complete. Disclose material agent involvement and actual human verification without generated boilerplate.
- For feature proposals, claimed gaps or significant design changes, separate observed behavior from inference. Test the strongest plausible existing alternative or counterexample, using the actual supported environment for environment-dependent claims where feasible. Prefer the least new contract; stop implementation and correct the issue if its premise is disproved.
- For maintainer-directed changes that add a stable public contract, runtime dependency, or material compatibility/support commitment, record the user need, alternatives, continuing maintenance cost and an explicit local product decision before implementation. Triage or green CI is not product approval; research is not implementation authorization. This does not restrict human-led outside contributors from proposing changes under local contribution rules or add a blanket approval gate for ordinary fixes.
- For a bug fix, include the minimal reproduction and a durable regression check when feasible, or explain why not. Report the environment and classify product, upstream/server or environment limitations; do not hide failures through broad skips or suppressions. For claims about another project, link its evidence as context; keep acceptance, validation and ownership local.
- If adding temporary tooling, identify its purpose, owner, local issue, evidence location and removal/review trigger. Prefer one-off manual execution over permanent CI for one-off work; justify new ongoing CI/test cost. Preserve stable supported tools and existing required checks.
- Before readiness and merge, recheck the base, head, focused diff, dependencies, actual CI/review results and unresolved findings. A skipped/stale/rate-limited bot review is not evidence of review. Preserve the repository's existing CI, security, contributor, independent review and release requirements; this guidance adds no new required check or merge authority.

**Verify the PR on GitHub.** Compare the base selector with the repository's
current default branch and inspect Files changed. With GitHub CLI, use
`gh repo view OWNER/REPO --json defaultBranchRef` and
`gh pr view NUMBER --repo OWNER/REPO --json baseRefName,headRefOid,isDraft`.
If the base differs, stop and confirm the documented exception. If the PR is
a draft or a prerequisite is open, wait. Repeat after retargeting or a new
commit and verify the diff, checks and review on the displayed commit.

Read the PRD, roadmap and local contributor guide before changing behavior. Implementation follows the roadmap work items; check the [analyzed subset](docs/SQL_SUBSET.md) before changing parser behavior. Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` before opening a PR. Preserve the project boundary: EXPLAIN, autofix, SQL execution, IDE/LSP and WASM are deferred. Offline mode requires no driver.

Use original fixtures based on versioned CUBRID documentation or observed disposable-instance behavior. Record source revision, privilege context and the smallest check covering the changed contract. Separate executed checks from expected outcomes. Keep compatibility statements within the evidence matrix.

Apply the [organization PR review standard](https://github.com/cubrid-lab/.github/blob/main/docs/PR_REVIEW_STANDARD.md). Check the current head, applicable checks and outstanding reviews. Obtain independent review for public APIs, library code, release notes and delivery workflows. Resolve review comments before merge.

## Try it on a real CUBRID

Before you change a rule or how the parser reads a statement, reproduce the current behavior on a real server. Run the same thing again after the change.

```bash
make try                             # start CUBRID in Docker and wait for it
make csql SQL="SELECT VERSION()"     # run one statement; without SQL it opens the shell
```

Run the statement with `make csql` and compare what CUBRID does with what the linter reports. The linter itself stays offline and never connects.

- If a command fails, for example because port 33000 is taken, stop and report it. Do not test another server instead.
- Start both runs from the same data: use tables of your own, and recreate them in between. Check first which tables your run drops or rewrites, because the database may already hold the person's tables.
- Show the person you work with the command, the CUBRID version and both results, and suggest that they run it themselves.
- While the server is running, also try the cases next to your change: quoted and Korean names, comments inside the statement, and the forms of the statement that the rule must not report. For a problem outside your task, follow "Report problems you find along the way" below.
- If Docker is not available, say that this was not run. Offline tests do not replace it.
- Changes to documentation only do not need it.
- When both runs are done, `make docker-down` stops CUBRID and keeps the data. If CUBRID was already running before you started, leave it running. Do not delete the Docker volumes unless the person asks: the data may be theirs.

## Report problems you find along the way

When you find a problem outside your current task, do not fix it in the same pull request, and do not leave it only in the chat. Reproduce it on a real CUBRID when the finding concerns database behavior, or reproduce a linter-only defect with an offline test, then file an issue in the repository whose code or documentation must change.

1. **Ask once, before the first issue.** Ask the person you work with whether you may file the problems you find in this task as issues from their account. A yes covers the whole task. If they already asked you to file issues, do not ask again.
2. **Reproduce it twice.** For database behavior, use the commands in "Try it on a real CUBRID", each time from fresh tables of your own. For a linter-only defect, such as a parser crash or a wrong diagnostic position, use a focused offline test; no server is needed.
3. **Search for duplicates.** Look at open and closed issues and pull requests, including merged ones. If it is already open, show the person that link instead. If a fixed problem is back, file a new issue that links the old one.
4. **File it and show the link.** Give a minimal reproduction, the expected and actual results, and the CUBRID, Rust and cubrid-sql-lint versions you used. Say that an AI agent found it, and specify whether the reproduction used a real server or an offline linter test; never claim both unless you ran both.

Show a draft instead of filing when the person has not said yes, when you could not run a required CUBRID or offline check, or when the two runs differ. Mark what you did not run as "not verified". If nobody can answer, put the draft in your final report.

- Worth an issue: a bug, documentation that does not match the real behavior, or something that works differently on a supported CUBRID version. Style preferences, guesses and general refactoring ideas are not.
- When the cause is in CUBRID itself or in another project outside cubrid-lab, show the person a draft instead of filing it. Those projects have their own process.
- File at most three issues per task, the ones that affect users most. List the others in your final report.
- Never put a vulnerability in a public issue, including a server crash or a way around a safety check; follow [SECURITY.md](SECURITY.md).
- Leave out passwords, connection details, and private code or data.

## Verify before you claim

For a claim about database behavior, "reproduced", "fixed" and "works" need output from a real CUBRID in the current task; reading the code or passing offline tests is not enough. For a linter-only claim, give the actual offline test output and explicitly mark live CUBRID as not applicable.

### Check an issue

Someone other than the finder should do this: another person, or an agent in a new session.

1. **Use only what the issue says.** Run its reproduction on fresh tables if it depends on database behavior, or run its offline linter reproduction. If you need a step that is not written there, note it.
2. **Find where it goes wrong.** For database behavior, run the statement with `make csql`. Compare the server result with the linter rule's documented purpose; lint rules may intentionally warn about valid SQL. For a linter-only defect, verify the parser or diagnostic result with a focused offline test.
3. **Check what is expected.** Compare with this repository's documentation and, for database behavior, with a supported CUBRID version. A documented limit is not a bug.
4. **Give one result:** reproduced, not reproduced, or not enough information, with the evidence below. Comment on the issue only if the person agreed. For an existing `good first issue`, give the result to the person instead.

A maintainer decides what happens next. Do not close, relabel or prioritize the issue because of your result.

### Check a fix

- Show that the new test fails without the fix and passes with it. Run both.
- For a rule change, show one statement that the rule must report and one that it must not; check CUBRID for each where the rule depends on database behavior.
- Run the cases next to the change again, not only the one from the issue.

### Evidence

Give the commit, the exact commands, the package versions, and the output of both runs. Include `SELECT VERSION()` output for a live check. Copy the output as it is. You may cut it with `...`, and you must remove passwords and private data. For anything that you did not run, write "not verified" and why.

### A separate server for checking

Use this for another CUBRID version or a clean database, so that the person's database is not touched. Never open existing data with another CUBRID version.

Choose a random number for this check and write it instead of `NNNN` in every command below, so that two checks at the same time never share a server. Docker Compose rejects the name if you leave `NNNN` in it. If port 33114 is taken, use another free port everywhere.

Then check that the name is free. Both commands must print nothing; otherwise choose another number.

```bash
docker ps -aq --filter label=com.docker.compose.project=cubrid-sql-lint-verify-NNNN
docker volume ls -q --filter label=com.docker.compose.project=cubrid-sql-lint-verify-NNNN
```

Start it, and repeat the settings on every command. For another version, also add `CUBRID_VERSION=11.2` to both:

```bash
make try COMPOSE_PROJECT_NAME=cubrid-sql-lint-verify-NNNN CUBRID_TEST_PORT=33114
make csql COMPOSE_PROJECT_NAME=cubrid-sql-lint-verify-NNNN CUBRID_TEST_PORT=33114 SQL="SELECT VERSION()"
```

The linter never connects, so only the `make` commands need these settings.

When all checks are done, remove the server that you started, and only that one. This deletes its data:

```bash
docker compose -p cubrid-sql-lint-verify-NNNN down -v
```

## Issue difficulty (separate from size)

Alongside the existing priority and size review, maintainers and authorized
triagers apply **one difficulty label only when the evidence supports it**:

- `difficulty: beginner`: basic repository skills and clear, bounded checks.
- `difficulty: intermediate`: project-specific implementation or focused
  integration and failure-case validation.
- `difficulty: advanced`: specialist protocol, concurrency, data integrity,
  security, compatibility or architecture knowledge and correctness risk.

Consult the affected current default-branch source, issue evidence, acceptance
criteria, dependencies and overlapping PRs; do not infer difficulty from size,
priority, the title or keywords. If evidence is insufficient, leave difficulty
unset and record why. Re-fetch the saved labels and verify the difficulty or
the recorded reason it remains unset; remove the intake label only after
overall triage is complete. Do not change unrelated labels, priority, size,
ownership or triage status solely to classify difficulty.

Autonomous agents must never relabel existing newcomer-reserved issues; only
human maintainers may classify them without changing the reservation. Difficulty
does not authorize implementation, workflow execution, merging or release.
See the [shared difficulty rubric](https://github.com/cubrid-lab/.github/blob/main/docs/ISSUE_DIFFICULTY.md)
for examples. Existing repository-specific review and validation rules remain
unchanged.
