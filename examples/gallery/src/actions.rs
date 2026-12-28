use inertia_rsc::{action, redirect, update_tag, ActionContext};

use crate::data::photos;

#[action]
pub async fn like(_cx: ActionContext, id: u32) -> laravel::Result<()> {
    if let Some(photo) = photos().iter_mut().find(|photo| photo.id == id) {
        photo.likes += 1;
    }
    update_tag("photos").await?;
    Ok(())
}

#[action]
pub async fn delete(_cx: ActionContext, id: u32) -> laravel::Result<()> {
    photos().retain(|photo| photo.id != id);
    update_tag("photos").await?;
    Ok(())
}

#[action]
pub async fn leave(_cx: ActionContext) -> laravel::Result<()> {
    redirect("/tour/inside/kitchen?from=action")
}
