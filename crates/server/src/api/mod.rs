//! /api/* uclari. Gruplar ayri dosyalarda; hepsi burada birlesir.

use crate::Shared;
use axum::Router;

mod auth;
pub mod common;
mod db_read;
mod db_write;
mod files;
mod info;
mod sync;
mod system;

pub fn routes() -> Router<Shared> {
    Router::new().merge(info::routes()).merge(auth::routes()).merge(db_read::routes())
        .merge(files::routes())
        .merge(system::routes())
        .merge(db_write::routes())
        .merge(sync::routes())
}
