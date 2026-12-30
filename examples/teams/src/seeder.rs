//! `teams db:seed`: two teams that share one person. Everyone's password is "password".
use laravel::db::seeder;
use laravel::model::create;

use crate::models::{self, Member, Role, Task, User};

#[seeder(default)]
pub async fn database() -> laravel::Result<()> {
    if User::query().first().await?.is_some() {
        return Ok(());
    }
    let mut people = Vec::new();
    for name in ["Robin", "Sam", "Kim", "Lee"] {
        let email = format!("{}@example.com", name.to_lowercase());
        people.push(
            create!(User {
                name: name,
                email: email,
                password: "password"
            })
            .await?,
        );
    }
    let [robin, sam, kim, _lee] = &people[..] else {
        return Ok(());
    };
    let garden = models::new_team("Garden", robin).await?;
    for (person, role) in [(sam, Role::Editor), (kim, Role::Viewer)] {
        create!(Member {
            team_id: garden.id,
            user_id: person.id,
            role: role
        })
        .await?;
    }
    for number in 1..=45 {
        let title = match number {
            45 => "Water the tomatoes".to_owned(),
            44 => "Repair the fence".to_owned(),
            _ => format!("Weed bed {number}"),
        };
        let user = if number == 44 { sam } else { robin };
        create!(Task {
            team_id: garden.id,
            user_id: user.id,
            title: title,
            done: number < 40
        })
        .await?;
    }
    let kitchen = models::new_team("Kitchen", sam).await?;
    create!(Task {
        team_id: kitchen.id,
        user_id: sam.id,
        title: "A secret recipe",
        done: false
    })
    .await?;
    Ok(())
}
