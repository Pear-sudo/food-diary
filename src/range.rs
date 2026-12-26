use jiff::{SignedDuration, Timestamp};
use serde::Deserialize;

use crate::error::{ApiError, ApiResult};

const DAY: SignedDuration = SignedDuration::from_hours(24);

#[derive(Deserialize)]
pub struct RangeParams {
    from: Option<Timestamp>,
    to: Option<Timestamp>,
}

/// A half-open [from, to) window.
#[derive(Clone, Copy)]
pub struct Range {
    pub from: Timestamp,
    pub to: Timestamp,
}

impl Range {
    /// The last 30 days unless told otherwise. The default end is years ahead, not now:
    /// an entry wrongly dated in the future has to stay visible to be corrected.
    pub fn new(from: Option<Timestamp>, to: Option<Timestamp>) -> ApiResult<Self> {
        let now = Timestamp::now();
        let range =
            Self { from: from.unwrap_or(now - DAY * 30), to: to.unwrap_or(now + DAY * 3650) };
        if range.from >= range.to {
            return Err(ApiError::bad_request("'from' must be earlier than 'to'."));
        }
        Ok(range)
    }

    /// Bounds as stored in the database.
    pub fn micros(&self) -> (i64, i64) {
        (self.from.as_microsecond(), self.to.as_microsecond())
    }
}

impl TryFrom<RangeParams> for Range {
    type Error = ApiError;

    fn try_from(params: RangeParams) -> ApiResult<Self> {
        Self::new(params.from, params.to)
    }
}
