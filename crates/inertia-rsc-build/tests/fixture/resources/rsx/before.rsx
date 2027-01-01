// With after.rsx: what can change while the app runs. Only markup differs, so that the holes are the same.
use inertia_rsc::rust_rsc::Props;
use inertia_rsc::Node;

pub fn page(price: u32, hint: Option<&str>, names: &[&str], rest: Props) -> Node {
    let total = price * 2; // a comment
    <section className="card">
        <p title={hint}>{price}</p>
        <a {...rest} className="late">Early</a>
        {names
            .iter()
            .filter(|name| !name.is_empty())
            .map(|name| <li key={*name}>{*name}</li>)}
        {names.iter().map(|name| <Name name={name} />)}
        <Panel style={prop_cases::Style { tone: "info", size: None }}>New</Panel>
        <b>{total}</b>
        <i lang={"en"}>{"One"}</i>
        <Link href="/films">Films</Link>
    </section>
}

pub struct NameProps<'a> {
    pub name: &'a str,
}

pub fn Name(NameProps { name }: NameProps<'_>) -> Node {
    <i>{name}</i>
}
