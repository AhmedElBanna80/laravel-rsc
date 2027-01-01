# Sprints

What comes after 1.8. Each sprint is one version on its own branch, and adds features a developer can use.
A sprint has a fixed content and no fixed length. What does not fit goes back to the list.

**Only the next sprint is planned.** What the last one taught goes into
[sprints/backlog.json](sprints/backlog.json), next to the open work. `scripts/plan-sprint.py` then has Jev judge
each item: what it is worth, how often it helps, how large it is, and whether a lesson asks for it. The items with the
most gain for their size come first, until the sprint is full. The numbers of each plan are kept in `sprints/`.

**A sprint is done when** its features have tests that failed first; the Rust and npm tests, all browser suites
and `tests/starter/run.sh` pass; the README, the roadmap and the audit say what is new; and someone who did not write
it has reviewed it. Since sprint 11 each change is a pull request. By the author's decision of 30 December 2026 it is merged
without asking when a reviewer of the code and one of the specification have approved its last commit, and the tests
have passed for it. GitHub runs all of them for each pull request and after each merge. Publishing stays the author's decision each time.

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

## Sprint 2 (1.10): quicker to write, and numbers

- [x] `npx inertia-rsc make page Venue`. The starter trial uses it, so Laravel's own checks judge what it writes.
- [x] The same page here and in Next.js, on Node and on Bun: `tests/compare/run.sh`.
- [x] The times of async components in the browser's Performance panel, through what React's own decoder reads.
- [ ] ~~Smaller content for repeated markup.~~ Tried on paper and left out: with compression it saves 1 to 5 kB for 1000
      rows. [The numbers](measurements.md#a-shorter-form-for-repeated-markup-tried-and-left-out).

**What it taught:** measuring found a defect that no test and no review had: Node kept every page for ten seconds,
1.4 GB under load. And a measurement can lie: `ab` called requests that it never sent "0 failed", `ps` left out most of the
memory, and Next.js answered with redirects at first. The review found that Next.js was also compressing its answers:
"4 to 5 times faster" became 2.5 times.

## Sprint 3 (1.11): fewer surprises

- [x] The checks run in Safari's and Firefox's engines too: `BROWSER=webkit examples/venues/run.sh`, or `firefox`.
- [x] `on_expire` tells a CDN which pages have changed.
- [x] `#[stored_page(static)]`: `store_pages` fails when a part of the page would be made for each visitor.
- [x] `cx.limit(Limit::per_minute(5))` in an action.
- [x] Objects that an action takes or returns are compared with the component's type, field by field.

**What it taught:** another engine finds what Chrome hides. When a page is left, Safari and Firefox report a stopped
request as an error, and the library showed it. And "the computer was busy" was the wrong explanation for a failed check:
macOS reported old files as changed. The review found twelve defects, two of them serious: types that contain each other no
longer compiled, and `typeof addNote` could be refused. A test for one of its findings passed without the fix at first,
so each such test is now also run without it.

## Sprint 4 (1.12): the editor helps

[The plan's numbers](sprints/4-plan.txt). Errors and jumps need the same thing, a language server for `.rsx` files.

- [x] A warning in development when Safari would show nothing of a page until its scripts have loaded.
- [x] Syntax colours and closing tags in VS Code.
- [x] The compiler's errors in the `.rsx` file, at the right line, and mistakes in the objects of an action too.
- [x] From a component in the markup to its file, and its props while typing.

**What it taught:** a check that fails now and then can be right. On every first visit since 1.4 the title of the page was
gone for about ten milliseconds, until server content brought its `<Head>`. And the instructions for a user must be run
as they are written: the extension could not be packaged that way. The review found fifteen defects, two of them serious.

## Sprint 5 (1.13): what the docs promise

[The plan's numbers](sprints/5-plan.txt).

- [x] A test that follows the README word by word in a new app.
- [x] Completion for the Rust inside `.rsx` files, through rust-analyzer.
- [x] The browser checks notice what disappears or jumps while a page loads.
- [x] A formatter for `.rsx` files.

**What it taught:** examples in the README did not compile, though it had been read many times; only a test that follows
it found them. The check for flicker found a `dynamic` part that React threw away for 300 ms, and also reported things
that were its own mistakes, so it needed tests of its own. It also found that a page
in a dialog opened 300 ms after its address, and vanished as long on the way back while you develop. Suggestions for Rust
cost 2 GB of memory while they are used. The review found eleven defects, and no input for which the
formatter loses text: the worst was a build that went on after the editor had closed.

## Sprint 6 (1.14): tested and quicker

[The plan's numbers](sprints/6-plan.txt). Two of the first four are not here. The guide for people who come from Next.js
turned out to exist: [from-nextjs.md](from-nextjs.md). And there is no Windows computer here, so Windows waits until the
repository is on GitHub. The encoder, which an experiment in another language showed to be slow, takes their place.

- [x] A helper to test a page or a component in a normal Rust test, with its slow parts.
- [x] Ready-made components for outside scripts such as analytics and maps, which wait for consent.
- [x] Less processor time to write the content of server components.

**What it taught:** the review found fifteen defects, and the worst were about consent: a visitor who took it back on a page
without the counter was still counted. A helper for tests can itself be wrong in silence: `find_all("ul li")` found
nothing, so a test that expects nothing passed. What it does not know is an error now. And a new check for a dialog passed
without the repair, because the page had fetched the photo before the check could change it. The repair of the
test helper was wrong itself at first: the movie app's own test found that it no longer saw a fallback. `Node::Text` and the names in
`ElementType` and `ClientReference` hold a `Cow` since 1.14; code that builds these by hand needs `.into()`.

## Sprint 7 (1.15): fewer surprises for visitors and in tests

[The plan's numbers](sprints/7-plan.txt).

- [x] Rust knows what a visitor has agreed to, so that the first HTML does not ask again.
- [x] A server action in a normal Rust test, with its form.
- [x] A test finds links that lead to no page, and TypeScript refuses such addresses.
- [x] Settings for Neovim and Helix, each tried out. Zed and JetBrains need an extension, and wait.

**What it taught:** what is new for one visitor must be looked at in what is stored for all: the first visitor's answer
about consent was in a stored page, until the review found it. A check of links that accepted everything looked as if it worked,
because every fresh app has a fallback route. Trying out is what makes settings true: Helix had no colours, and Neovim
started the server in the wrong folder. The review found fifteen defects; one was none, because it had looked only at
the first document of a visit and not at a click.

## Sprint 8 (1.16): large pages, and the library used for its own texts

[The plan's numbers](sprints/8-plan.txt).

- [x] A stored page refuses `Consent` as an argument. The rest of this guard was there since 1.7.
- [ ] An action that redirects, answered in one request: waits for Laravel. The new page has its own route and middleware,
  and Laravel Rust 0.7 fixes the route and the address once for each request. Asking itself over HTTP, as Next.js does,
  would lose the visitor's address and needs a port that a test does not have.
- [x] A documentation site: [examples/docs](../examples/docs).
- [x] Several Node processes for large first visits: about four times as many answers a second.
- [x] Not in the plan: a page noticed no lost connection when it went before the scripts ran. A check that failed one time in
  three had shown it.

**What it taught:** a check that fails now and then can be right: look for the order of events that breaks it before calling
it noise. Using the library for its own texts found what no test had: `//!` in an `.rsx` file, and links that nobody
had checked. A repair needs the opposite case too: the one for a lost connection made visits wait for ever when the
browser was wrong and the server slow. The review found that, and four smaller things.

## Sprint 9 (1.17): what the site and the review asked for

[The plan's numbers](sprints/9-plan.txt).

- [x] A Node process that crashes is started again, and the app reports when Node does not answer.
- [x] Markdown: ids for headings, `HEADINGS`, and links that are checked while the app is built.
- [x] Colours for code in Markdown, made while the app is built.
- [x] An error names the component, its line and the async components around it.
- [x] Not in the plan: `on_request_error` had no route for errors in components. The test of the first item found it.
- [x] Not in the plan: three checks that failed on a busy computer. They compared with a fixed time what is about an order.

**What it taught:** what watches must not stand in the way: to see whether a page had HTML, the first version read every
answer to its end, also one that an app streams for minutes. A function that says "the same as the page does" has to use the
page's code, or it is only almost the same. Whatever starts something again needs an end. And a test that skips itself when a
port is in use was skipped in every full run, without a word. The review found all four, and six smaller things.

## Sprint 10 (1.18): an ordinary business app

[The plan's numbers](sprints/10-plan.txt).

- [x] No test skips itself without a word.
- [x] An app with accounts, teams, permissions and forms: [examples/teams](../examples/teams).
- [x] A guide for AI coding agents that `init` puts in a new app.
- [x] Long lists: the next rows come while the visitor scrolls, with Laravel's pagination.
- [x] Not in the plan: what an agent met that made a guest book with only the guide. A reached limit can be a message in the form,
      Node says when it runs React's development build, `--help` helps, and forms have no field called `undefined`.

**What it taught:** an ordinary app needed seven things that three example apps had never asked for, most of them around accounts.
An agent that has only the guide finds in five minutes what its author no longer sees. An improvement of the compiler (values that are
read before a slow part starts) broke code that had compiled: the tests had what should change, and nothing that should stay.
And an example is copied, so it needs limits, transactions and an answer to two requests at once, like an app. The review found
these. One of its findings passed the first test that was written for it, also without the repair: the slow part was too fast.

## Sprint 11 (1.19): on GitHub, and pages that follow changes

Its plan is [milestone 1.19](https://github.com/AhmedElBanna80/laravel-rsc/milestone/1), after the order of
[sprint 10's numbers](sprints/10-plan.txt).

- [x] The tests run on GitHub, on Linux: everything for each pull request, and again after a merge. In between, two days had used
      up the month's minutes, and they ran on the author's computer (#26). The repository is public now, so they cost nothing.
- [x] Also not in the plan, from the first full runs on a busy Mac: Vite compares files when asked to, also on macOS (#47), and checks
      that depended on how busy the computer was (#25, #29, #40, #42).
- [ ] A tag makes a release with the packages as files. The tag of this version is the first to try it.
- [x] Live pages: server content as a live prop. The team app shows what others change.
- [x] Not in the plan: what the tests on GitHub and the reviews found. #13, #14, #15, #18, #19, a test helper that depended on how
      fast the database was, and an older live answer that undid an action on screen.
- [x] Not in the plan: a message from an action that was lost when the list grew meanwhile, or a page was open in a slot (#23).
- [x] Not in the plan: a form that is still there after its action redirected lost its state, and when the next page failed
      inside a layout with that form, no action ended any more (#21).
- [ ] Build output does not fill the disk. It waits for the author.

**What it taught:** a slow computer is a good tester. The first runs on GitHub found three faults of the library that a fast one had
not shown, and they looked like noise at first: a photo that flickered, an error that React repaired by itself, and a test helper
that sometimes missed the fallback.
Repeating a test ninety times, with the real cause printed, found in fourteen minutes what reading had not.
Of the repairs in this sprint, most had a mistake of their own that the next review found: a wait that could last for ever,
a loop without a limit, a message that never went away. A repair needs a review as much as a feature does.

## Sprint 12 (1.20): what the reviews left

The plan is after the order of [these numbers](sprints/11-plan.txt), where these come before static export (#3) and the answers of a language model (#2).

- [x] A form in a layout keeps its state when the visitor turns out to be signed out (#24).
- [x] The team app invites people, and does not tell its owner who has an account (#7).
- [x] Content that is open in a `<Slot>` follows changes too (#17).
- [x] Node may have another address (#6). Not tried with another computer yet.
- [ ] An extension for Zed (#1). It is built and its parts are tested; nobody has looked at it in Zed yet.
- [x] Not in the plan: of two builds that end together while you develop, only the newest starts the app (#45).

**What it taught:** a page inside another page has twice as many moments at which something can go wrong. The review of "follows changes
too" found six faults in what every test had passed, most of the same kind: something else had happened between a question and its
answer. The checks now make that happen on purpose. Three more rounds found faults in the repairs, and one of them came from the
review's own advice.
Two failures looked like chance. In Firefox a list grew between press and release, and the click hit another line; and a stored page's
test heard the errors of its neighbour. Once the cause was known, the second could be made to happen every time.
Only the full run found that an example in the README had no place in the check that compiles them.
A test can hide what it is about: the one for another address had put the file on this computer that the other one needs.

## Sprint 13 (1.21): answers that take long, and hosts without a server

In the order of [these numbers](sprints/12-plan.txt).

- [x] The answer of a language model appears in a page while it is written (#2), about three times a second: that is React's own pace.
      With Laravel's fake, and with a stand-in for a model server; not tried with a real model.
- [x] A command writes pages that are the same for everyone as plain files (#3). Opened in a browser from a small file
      server; not tried with a real host.
- [x] Browser checks record what is there for a short time, instead of being in time for it (#41).
- [x] Three gaps in the script that runs the tests on this computer (#27).
- [x] A mistake saved while the app restarts leaves the last good app running, when the build makes one program (#46).

**What it taught:** a test that is written to fit the code proves nothing. The refusal of an `<Image>` in a page for a file looked where
its address never is, and the test had an address written by hand, in just that place. A check in the team app passed also without
the code it guards. From now on that code is taken away once for each new check, and the check must fail (#57).
A wait that ends without a word hides a fault for a long time: one had waited 30 seconds in every run for a request that it could not
recognise.
Every repair of this sprint went through a review again, and half of them needed another one: a limit for all visitors that one could use up,
a refusal that hit pages without a fault, a program that was started with the wrong arguments.

## Sprint 14 (1.22): a change that is there at once, and checks that prove themselves

In the order of [these numbers](sprints/13-plan.txt).

- [x] Eleven checks in the browser run without the code they guard, each week, and must fail then (#57). Three of the first
      eleven did not: one looked at a single moment, one passed because the stored page was fast as well, and one page was
      also brought up to date in another way.
- [x] The command that writes pages as files stops at a page whose first HTML failed, with its address and the error (#58).
- [x] While you develop, a changed text or plain attribute is on screen in 0.1 to 0.4 seconds instead of 4 or more (#59). Other changes
      of the markup, such as a new tag, still wait for the build.
- [x] Pages as files also work at a path of their host (#60), such as `/project/`. Opened in a browser from a small file server that has
      them there; not tried with a real host.
- [x] Seven more checks are proved by taking their code away (#70): hydration, pages without Node, streaming, that a stored page has no
      cookies and nothing from the session of its first visitor, and that a CDN never gives one visitor what is for another. One older check
      for the CDN had proved nothing: its page was not one for a CDN.
- [x] Not in the plan: a page that once came without the HTML of its slow parts (#68). The likely cause: Node closed a connection in the
      moment in which Rust used it again. Node now keeps idle connections longer than Rust does, and Rust logs a warning when a request for
      slow parts fails.
- [x] Not in the plan: each folder of the library has an `EGM.md`, which says what it offers and what must stay true. A test fails when one
      cites a name with its file, and the file no longer has it.

**What it taught:** a check can look at the wrong thing and nobody sees it. Four of the older ones still passed when the code they guard was
gone; eighteen of them now run without that code in a weekly job, and must fail. So far that job was started by hand.
A fault that comes once in hundreds of loads is found by making its moment come often, not by waiting for it. And what fails in silence
is taken for noise: the lost connection had left no line in any log.
Notes on the code must be compared with the code. Reviewers found false ones in several folders.

Still open from it: a photo that once was not there after a reload in WebKit (#51). It has not come again.

## Sprint 15 (1.23): from your computer to a server

In the order of [these numbers](sprints/14-plan.txt). Together these are 10 points where a sprint has 8, so the last one may wait. The site for
the documentation is not among them: whether it goes online is the author's decision. When
each is done is in its issue.

- [x] A guide and a tested container file that bring an app and its Node process to a server, from a real release build (#80). GitHub
      builds it for the gallery and for Laravel's starter app. Not tried on a real host.
- [x] A script loads pages thousands of times, also while Node is started again, and fails when one lacks a part,
      a request hangs or the memory keeps growing (#81). Without the repair of #68,
      39 of 1280 pages lacked the HTML of a slow part, and with it none. It also found that a page whose Node process was started again
      lost its parts without a word in the log.
- [x] While you develop, a new tag without Rust code is on screen in less than a second too: after 0.1 to 0.3 seconds in the movie app,
      also around Rust code (#82). The experiment came first: a debug page with 1000 rows takes 8.1 ms instead of 6.3, and the build as long as
      before. The compiled files of a release build are the same.
- [x] The part of an address after the question mark has one Rust type, which the page reads and its links write, and TypeScript checks it
      (#86). [The design](designs/typed-query.md).

**What it taught:** an example can use the wrong thing without anyone seeing it. The movie app read its address with axum's `Query`, which
has the same name as Laravel's and answers a wrong value with an error. A guard goes blind when something is added to what it counts: the check
of links would have passed without seeing one. Each repair needed a review too: the first one for a default that called itself left another way
to the same fault. And what differs between two machines must be measured on both: a Mac refuses some of many connections at
once, and GitHub's Linux does not.

Still open from it: a photo that once was not there after a reload in WebKit (#51). It has not come again.

## Sprint 16 (1.24): what older browsers and everyone can use

In the order of [these numbers](sprints/15-plan.txt). Together these are 9 points where a sprint has 8, so the last one may wait.

- [x] The checks also run in old browsers, and what fails there is repaired (#90). Each week Chromium 112 runs those of all examples, and Firefox
      113 those of two, without the few that an old browser cannot do. Vite also builds for Chrome 111, where React does not see which button was
      pressed, so that one is not supported. No old Safari is run. A test compares the browser functions in the package's TypeScript with MDN's
      data. Found: in Chrome before 120, Firefox before 115 and Safari before 17, a page with a `<Link>` to a full address, such as
      `https://…`, disappeared.
- [x] An enum of Rust goes to a client component as it is, and a name that the component does not know stops `cargo build` (#91).
- [x] A build shows how large the scripts of each page are, and fails when one grows over the limit of the app (#83). Pages written in
      Rust add no scripts, and Vite does not know their names. It looks at what every page loads, with one thing that is fetched later: Vite does
      not know which of them a page shows together.
- [x] The examples and the library's own components are checked for accessibility in the browser tests, and what is found is repaired (#92).
      Found in the library: the keyboard could not scroll a code block of Markdown, and the red box for a failure, which shows while you develop,
      had no background of its own, so it was hard to read on a dark page. Found in the examples: pages without `<main>` or `<h1>`, skipped levels
      of headings, empty table headers, and two buttons whose name did not have the text that one sees. The buttons of the
      venues were hard to read in WebKit on Linux in the dark. In production mode, a crawler looks at one page of each kind, without signing in:
      pages that differ only in a number, or after the `?`, are of one kind. The checks of each example look at some things that open. No check
      covers the red box, what is inside a video or map of Google, the page of an invitation that is over, or pages that no link and no list in
      a `run.sh` leads to. That tool finds only some faults, and a run says in how many places it could not decide. Nobody has tried the examples with a
      screen reader.

**Repaired besides:** a component with a TypeScript error stopped the Rust build when a page gave it an enum or a struct (#96). Now it
compiles. What has fields stops the page instead, because only the component says which of them the browser may have.

**To change in an app:** an enum with `#[typescript]` now brings its own way to a client component, under the names that serde gives it.
An app that wrote that itself, with `impl Accepts<ts::string>` for the enum or for a reference to it, no longer compiles ("conflicting
implementations") until it takes that out. That is not so for an enum that the README does not accept there,
such as one with data or with a skipped name.

**What it taught:** a check can see nothing and still pass. The one for accessibility looked at an error page, at a sign-in page instead of the
list behind it, and passed over links that did not open, until it had to say where it was. A text in this repository can stop a build, because
the documentation site compiles it: a name in `<…>` outside of code did. What is easy to read in one browser may not be in another: plain
buttons in the dark were not, in WebKit on Linux only. And the quickest repair for #96 would have sent whole structs to the browser. Reviews
found that it still did so for a struct without names for its fields. They also found a task in the next plan that had been built in 1.16.

## Sprint 17 (1.25): see what is wrong, sooner

In the order of [these numbers](sprints/16-plan.txt). Together these are 10 points where a sprint has 8, so the last one may wait. What "done"
means is in each issue.

- [x] `inertia-rsc/playwright` brings more helpers for an app's own tests in a browser (#100).
- [x] Warnings of the build are on the page while you develop (#99): a TypeScript error in a client component, because of which Rust does not
      check what the component is given. Not the warnings of the Rust compiler, which are in the terminal.
- [x] The `.rsx` compiler warns about markup that keeps people from using a page (#102).
- [x] A command brings an app to a new version of the library (#104). It has not installed a published package yet, because there is none.

**Repaired besides:** a test of the quick markup measured time, and failed once on a busy computer (#109).

**What it taught:** a check that also passes without the repair proves nothing. One for a page with parts that hydrate late passed either way,
until the delay was made on purpose. What one believes of a tool must be tried: cargo's warnings were said to be hidden while
developing, and they are not. The warnings about markup were wrong at first for some things that are right, such as a button named by a
label, so the examples and the documentation were its best test. And files that people write have more forms than one thinks of: the
command for a new version read `Cargo.toml` in the usual way only, and the reviews found a workspace, a table for one crate and another
order of the tables.

## Sprint 18 (1.26): from nothing to a large app

In the order of [these numbers](sprints/17-plan.txt). What "done" means is in each issue.

- [x] The commands of the guide are tried from a registry on the same computer, with two versions of the packages (#111): the real 1.19.0, and
      the newest. npm and cargo fetch them from a server, as they will fetch published ones, but cargo is told
      that it stands for crates.io. Nothing had to be repaired.
- [ ] How the library does in an app with hundreds of components is measured, and what it makes slow is repaired (#112).
- [ ] A guide builds a small app in short steps, and a test follows each (#113).

## Not in the list

- A real app outside this repository, used by real people.
- Publishing to crates.io and npm. **The author's steps:** [publishing.md](publishing.md).
- Client components written in Rust: first a small prototype, and only when the author asks for it.
- Next.js's file conventions, and features of Next.js that no app here has asked for. The reasons are in
  [nextjs-audit.md](nextjs-audit.md).
