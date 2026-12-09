//! /api/* uclari. Gruplar ayri dosyalarda; hepsi burada birlesir.

use crate::Shared;
use axum::Router;

mod info;

pub fn routes() -> Router<Shared> {
    Router::new().merge(info::routes())
}
