use laravel::http::{Middleware, Next, Request, Response};

/// Prepares each request for [`Rsc`](crate::Rsc). Create it with
/// [`middleware!`](crate::middleware!).
#[derive(Debug, Clone)]
pub struct RscMiddleware {
    build: &'static str,
}

/// What the middleware leaves in the request.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Prepared {
    pub(crate) build: &'static str,
}

impl RscMiddleware {
    #[doc(hidden)]
    pub fn new(build: &'static str) -> Self {
        Self { build }
    }
}

impl Middleware for RscMiddleware {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        let mut request = request.into_http();
        request
            .extensions_mut()
            .insert(Prepared { build: self.build });
        Ok(next.run(Request::from_http(request)).await)
    }
}
