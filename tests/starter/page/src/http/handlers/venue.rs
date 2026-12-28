use inertia_rsc::Rsc;
use laravel::inertia::{self, Page, props};

inertia_rsc::rsx_mod!(venue);

pub async fn show(rsc: Rsc) -> laravel::Result<Page> {
    let content = rsc.render(venue::venue_page("Kasteel")).await?;
    Ok(inertia::render("Venue", props! { content => content }))
}
