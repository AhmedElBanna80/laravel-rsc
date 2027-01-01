use inertia_rsc::rust_rsc::Props;
use inertia_rsc::Node;

pub fn page(price: u32, hint: Option<&str>, names: &[&str], rest: Props) -> Node {
    let total = price * 2;
    <article id="one" className="card new" hidden>
        <h2>Price <small>(new)</small></h2>
        <br />
        <div className="around">
            <p className="first" title={hint} lang="en">{price} euro</p>
        </div>
        <a className="early" {...rest}>Late</a>
        <ul className="names">
            {names
                .iter() // another comment
                .filter(|name| !name.is_empty())
                .map(|name| <li className="name" key={*name}><em>{*name}</em>!</li>)}
        </ul>
        {names.iter().map(|name| <li key="same"><Name name={name} /></li>)}
        <><Panel style={prop_cases::Style { tone: "info", size: None }}>Newer</Panel></>
        {total}
        <p dangerouslySetInnerHTML="<i>1</i>" />
        <hr />
        <i lang={"fr"} title={"a \"b\" \u{e9}\t"}>{" Deux\n \\ '"}<b>{"{}"}</b></i>
        <Link href="/films">Films <b>here</b></Link>
    </article>
}

pub struct NameProps<'a> {
    pub name: &'a str,
}

pub fn Name(NameProps { name }: NameProps<'_>) -> Node {
    <><i title="name">{name}</i></>
}
