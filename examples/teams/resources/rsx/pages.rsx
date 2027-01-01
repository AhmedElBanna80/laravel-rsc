use inertia_rsc::{Node, Sealed};
use laravel::auth::Authorizable;

use crate::actions;
use crate::models::{self, Invitation, Member, Person, Task, Team, TeamOfUser, TeamPolicy, User};

pub fn sign_in() -> Node {
    <main className="page narrow">
        <Head><title>Sign in</title></Head>
        <h1>Sign in</h1>
        <AccountForm save={actions::sign_in} button="Sign in" />
        <p>No account yet? <Link href="/sign-up">Sign up</Link></p>
    </main>
}

pub fn sign_up() -> Node {
    <main className="page narrow">
        <Head><title>Sign up</title></Head>
        <h1>Sign up</h1>
        <AccountForm save={actions::sign_up} button="Sign up" isNew />
        <p>You have an account? <Link href="/sign-in">Sign in</Link></p>
    </main>
}

struct BarProps<'a> {
    user: &'a User,
}

fn Bar(BarProps { user }: BarProps) -> Node {
    <header className="bar">
        <Link href="/">Teams</Link>
        <span className="who">{&user.name}</span>
        <form action={actions::sign_out}><button>Sign out</button></form>
    </header>
}

pub fn home(user: &User, teams: &[TeamOfUser]) -> Node {
    <>
        <Bar user={user} />
        <main className="page">
            <Head><title>Your teams</title></Head>
            <h1>Your teams</h1>
            <ul className="teams">
                {teams.iter().map(|team| <li key={team.id}>
                    <Link href={format!("/teams/{}", team.id)}>{&team.name}</Link>
                    <span className="muted">
                        {format!("{} · {} open", team.role.name(), team.open)}
                    </span>
                </li>)}
            </ul>
            {if teams.is_empty() {
                <p className="muted">
                    You are in no team yet. Start one, or ask for an invitation to one.
                </p>
            } else {
                <></>
            }}
            <h2>A new team</h2>
            <TextForm
                save={actions::add_team}
                name="name"
                label="Name of the team"
                button="Start"
            />
        </main>
    </>
}

pub async fn team(
    user: &User,
    member: &Member,
    team: &Team,
    tasks: &[Task],
    more: Option<String>,
) -> laravel::Result<Node> {
    let may_add = user.can(TeamPolicy::add_task, member).await?;
    let may_manage = user.can(TeamPolicy::manage, member).await?;
    let mut rows = Vec::new();
    for task in tasks {
        let may_change = user.can(TeamPolicy::change_task, (member, task)).await?;
        rows.push(<Row key={task.id} task={task} may_change={may_change} />);
    }
    Ok(<>
        <Bar user={user} />
        <main className="page">
            <Head><title>{&team.name}</title></Head>
            <h1>{&team.name}</h1>
            {if may_add {
                <TextForm
                    save={actions::add_task.bind(Sealed(team.id))}
                    name="title"
                    label="New task"
                    button="Add"
                />
            } else {
                <p className="muted">You can look, but not change anything.</p>
            }}
            <Slot name="task" />
            <ul className="tasks">{rows}</ul>
            {more.map(|more| <Link href={more} whenVisible className="more">Show more tasks</Link>)}
            <h2>People</h2>
            <Suspense fallback={<p className="muted">Loading…</p>}>
                <People team={team.id} user={user.id} may_manage={may_manage} />
            </Suspense>
            {if may_manage {
                <Suspense>
                    <Invitations team={team.id} />
                </Suspense>
            } else {
                <></>
            }}
            {if may_manage {
                <MemberForm
                    save={actions::invite.bind(Sealed(team.id))}
                    roles={["viewer", "editor", "owner"]}
                />
            } else {
                <></>
            }}
        </main>
    </>)
}

struct AboutProps<'a> {
    task: &'a Task,
    author: Option<&'a User>,
}

fn About(AboutProps { task, author }: AboutProps) -> Node {
    <>
        <p className="state">{if task.done { "Done" } else { "Open" }}</p>
        <p className="muted">
            {author.map(|author| format!("Added by {}", author.name))}
        </p>
    </>
}

/// Over the page of the team: the list stays where it is.
pub fn task_panel(task: &Task, author: Option<&User>) -> Node {
    <aside className="panel" aria-label="Task">
        <h2>{&task.title}</h2>
        <About task={task} author={author} />
        <Link href={format!("/teams/{}", task.team_id)}>Close</Link>
    </aside>
}

/// The same on a page of its own, for example from a bookmark.
pub fn task(user: &User, task: &Task, author: Option<&User>) -> Node {
    <>
        <Bar user={user} />
        <main className="page narrow">
            <Head><title>{&task.title}</title></Head>
            <h1>{&task.title}</h1>
            <About task={task} author={author} />
            <Link href={format!("/teams/{}", task.team_id)}>All tasks</Link>
        </main>
    </>
}

pub fn invitation(user: &User, invitation: &Invitation, team: &Team) -> Node {
    <>
        <Bar user={user} />
        <main className="page narrow">
            <Head><title>{format!("Join {}", team.name)}</title></Head>
            <h1>{format!("Join {}", team.name)}</h1>
            <p>{format!(
                "You are invited to this team as {}.",
                invitation.role.name().to_lowercase()
            )}</p>
            <form action={actions::accept_invitation.bind(Sealed(invitation.id))}>
                <button>Accept</button>
            </form>
        </main>
    </>
}

pub fn no_invitation(user: &User) -> Node {
    <>
        <Bar user={user} />
        <main className="page narrow">
            <Head><title>No invitation</title></Head>
            <h1>This invitation is over</h1>
            <p>It was accepted or withdrawn, or there is a newer email.</p>
        </main>
    </>
}

struct RowProps<'a> {
    task: &'a Task,
    may_change: bool,
}

fn Row(RowProps { task, may_change }: RowProps) -> Node {
    <li className={if task.done { "task done" } else { "task" }}>
        <Link href={format!("/tasks/{}", task.id)} into="task">{&task.title}</Link>
        {if may_change {
            <TaskButtons
                title={&task.title}
                finish={actions::finish_task.bind(task.id).bind(!task.done)}
                remove={actions::remove_task.bind(task.id)}
                done={task.done}
            />
        } else {
            <></>
        }}
    </li>
}

struct PeopleProps {
    team: i64,
    user: i64,
    may_manage: bool,
}

async fn People(
    PeopleProps {
        team,
        user,
        may_manage,
    }: PeopleProps,
) -> laravel::Result<Node> {
    let people: Vec<Person> = models::people(team).await?;
    Ok(<ul className="people">
        {people.iter().map(|person| <li key={person.member}>
            {&person.name} <span className="muted">{person.role.name()}</span>
            {if may_manage && person.user != user {
                <form action={actions::remove_member.bind(person.member)}>
                    <button aria-label={format!("Remove {}", person.name)}>Remove</button>
                </form>
            } else {
                <></>
            }}
        </li>)}
    </ul>)
}

struct InvitationsProps {
    team: i64,
}

/// Only an owner sees these: they are the addresses that owners have typed.
async fn Invitations(InvitationsProps { team }: InvitationsProps) -> laravel::Result<Node> {
    let invitations = Invitation::all_open(team).await?;
    Ok(<ul className="invited">
        {invitations.iter().map(|invitation| <li key={invitation.id}>
            {&invitation.email} <span className="muted">
                {format!("invited as {}", invitation.role.name().to_lowercase())}
            </span>
            <form action={actions::withdraw_invitation.bind(invitation.id)}>
                <button aria-label={format!("Withdraw {}", invitation.email)}>Withdraw</button>
            </form>
        </li>)}
    </ul>)
}
