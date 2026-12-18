use laravel::prelude::*;

use crate::http::handlers::{photos, welcome};

pub fn routes(route: &mut Router) {
    route.get("/", photos::index);
    route.post("/photos", photos::store);
    route.get("/welcome", welcome::show);

    route.fallback(async || laravel::abort(404));
}
