use crate::db::{Db, Sql};
use cyberlab_domain::Result;

pub async fn ping(db: &Db) -> Result<()> {
    db.get().await?.scalar::<i32>("SELECT 1", &[]).await?;
    Ok(())
}
