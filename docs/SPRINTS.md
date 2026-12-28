# Sprints

What comes after 1.8. Each sprint is one version on its own branch, and adds features a developer can use.
A sprint has a fixed content and no fixed length. What does not fit goes back to the list.

**Only the next sprint is planned.** What the last one taught goes into
[sprints/backlog.json](sprints/backlog.json), next to the open work. `scripts/plan-sprint.py` then has Jev judge
each item: what it is worth, how often it helps, how large it is, and whether a lesson asks for it. The items with the
most gain for their size come first, until the sprint is full. The numbers of each plan are kept in `sprints/`.

**A sprint is done when** its features have tests that failed first; the Rust and npm tests, all browser suites
and `tests/starter/run.sh` pass; the README, the roadmap and the audit say what is new; and someone who did not write
it has reviewed it. Merging to `master` is the author's decision each time, and so is publishing.

## Sprint 1 (1.9): a new app starts in minutes

- [x] Laravel Rust 0.7, and any patch of it.
- [x] `npx inertia-rsc init` sets up an existing app.
- [x] `tests/starter/run.sh`: Laravel's own starter app, installed as a stranger would.
- [x] A change to an `.rsx` file keeps the page as it is in an app with Tailwind.
- [x] `npx inertia-rsc doctor` names what is wrong in an app.
- [x] A security review by someone who did not write the code: nine findings, none of them high. Seven are fixed. Two are
      rules for the app, and the README states them: what global middleware puts on a request, and exceptions
      to the check for forged requests.
- [x] The tests on Linux, and a weekly look for new versions, on GitHub Actions. **The workflows have not run
      on GitHub yet,** because the repository is not there. The Rust and npm tests did run in a Linux container.

**What it taught:** the tests passed here and failed in a fresh copy, because they relied on folders that only this
computer had. A review finds what tests do not: a picture route could read files outside its folder.

## Not in the list

- A real app outside this repository, used by real people.
- Publishing to crates.io and npm. **The author's steps:** [publishing.md](publishing.md).
- Client components written in Rust: first a small prototype, and only when the author asks for it.
- Next.js's file conventions, and features of Next.js that no app here has asked for. The reasons are in
  [nextjs-audit.md](nextjs-audit.md).
