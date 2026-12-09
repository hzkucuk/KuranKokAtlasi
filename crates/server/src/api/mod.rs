//! /api/* uclari. Gruplar ayri dosyalarda; hepsi burada birlesir.

use crate::Shared;
use axum::Router;

mod auth;
pub mod common;
mod db_read;
mod info;

pub fn routes() -> Router<Shared> {
    Router::new().merge(info::routes()).merge(auth::routes()).merge(db_read::routes())
}
