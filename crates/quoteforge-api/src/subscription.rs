use async_graphql::{Context, Result, Subscription};
use futures::{Stream, StreamExt};

use crate::context::ApiContext;
use crate::model::GqlEvent;

/// Live event stream root.
pub struct Subscription;

#[Subscription]
impl Subscription {
    /// Stream of engine events (quoted / pulled / filled / rejected).
    async fn quote_events(
        &self,
        ctx: &Context<'_>,
    ) -> Result<impl Stream<Item = GqlEvent> + 'static> {
        let c = ctx.data::<ApiContext>()?;
        Ok(c.events.subscribe().map(GqlEvent::from))
    }
}
