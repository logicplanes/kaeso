use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::error::ApiError;

pub const DEFAULT_LIMIT: u32 = 20;
pub const MAX_LIMIT: u32 = 100;
// For lists whose rows are short and read in one statement, such as members: one answer can hold the whole list.
pub const MAX_LIMIT_SHORT_ROWS: u32 = 1000;

#[derive(Clone, Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct PageParams {
    #[doc = "How many items to return, 1 to 100. Default 20."]
    #[param(minimum = 1, maximum = 100, example = 20)]
    pub limit: Option<u32>,
    #[doc = "The `next_cursor` of the previous page."]
    pub after: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ShortRowsParams {
    #[doc = "How many items to return, 1 to 1000. Default 20."]
    #[param(minimum = 1, maximum = 1000, example = 20)]
    pub limit: Option<u32>,
    #[doc = "The `next_cursor` of the previous page."]
    pub after: Option<String>,
}

#[derive(Clone, Copy, Debug)]
pub struct Page<C = Uuid> {
    pub limit: u32,
    pub after: Option<C>,
}

impl PageParams {
    pub fn page(&self) -> Result<Page, ApiError> {
        self.page_by(decode)
    }

    pub fn page_of(&self, ids: Option<&[Uuid]>) -> Result<Page, ApiError> {
        Ok(self.page()?.holding(ids, self.limit))
    }

    pub fn page_by<C>(&self, decode: impl Fn(&str) -> Option<C>) -> Result<Page<C>, ApiError> {
        checked(self.limit, MAX_LIMIT, self.after.as_deref(), decode)
    }
}

impl ShortRowsParams {
    pub fn page(&self) -> Result<Page, ApiError> {
        checked(
            self.limit,
            MAX_LIMIT_SHORT_ROWS,
            self.after.as_deref(),
            decode,
        )
    }

    pub fn page_of(&self, ids: Option<&[Uuid]>) -> Result<Page, ApiError> {
        Ok(self.page()?.holding(ids, self.limit))
    }
}

fn checked<C>(
    limit: Option<u32>,
    max: u32,
    after: Option<&str>,
    decode: impl Fn(&str) -> Option<C>,
) -> Result<Page<C>, ApiError> {
    let limit = limit.unwrap_or(DEFAULT_LIMIT);
    if !(1..=max).contains(&limit) {
        return Err(ApiError::invalid(
            "limit",
            format!("`limit` must be between 1 and {max}."),
        ));
    }
    let after = match after {
        None => None,
        Some(c) => Some(decode(c).ok_or_else(|| {
            ApiError::invalid("after", "`after` is not a cursor from a previous page.")
        })?),
    };
    Ok(Page { limit, after })
}

impl<C> Page<C> {
    // A list narrowed to `ids` answers with all of them unless the caller asks for less.
    fn holding(mut self, ids: Option<&[Uuid]>, asked: Option<u32>) -> Page<C> {
        if ids.is_some() && asked.is_none() {
            self.limit = MAX_LIMIT;
        }
        self
    }

    pub fn fetch(&self) -> i64 {
        i64::from(self.limit) + 1
    }
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "A page of results.")]
pub struct List<T> {
    #[doc = "The items."]
    pub data: Vec<T>,
    #[doc = "Whether more items follow."]
    pub has_more: bool,
    #[doc = "Pass as `after` to get the next page; `null` on the last page."]
    pub next_cursor: Option<String>,
}

impl<T> List<T> {
    pub fn complete(data: Vec<T>) -> List<T> {
        List {
            data,
            has_more: false,
            next_cursor: None,
        }
    }

    pub fn from_rows<R>(
        page: &Page,
        rows: Vec<R>,
        id: impl Fn(&R) -> Uuid,
        map: impl Fn(R) -> T,
    ) -> List<T> {
        List::from_page(page, rows, |r| encode(id(r)), map)
    }

    pub fn from_page<R, C>(
        page: &Page<C>,
        mut rows: Vec<R>,
        cursor: impl Fn(&R) -> String,
        map: impl Fn(R) -> T,
    ) -> List<T> {
        let has_more = rows.len() > page.limit as usize;
        rows.truncate(page.limit as usize);
        let next_cursor = if has_more {
            rows.last().map(cursor)
        } else {
            None
        };
        List {
            data: rows.into_iter().map(map).collect(),
            has_more,
            next_cursor,
        }
    }
}

pub fn encode(id: Uuid) -> String {
    URL_SAFE_NO_PAD.encode(id.as_bytes())
}

pub fn decode(cursor: &str) -> Option<Uuid> {
    let bytes = URL_SAFE_NO_PAD.decode(cursor).ok()?;
    Uuid::from_slice(&bytes).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_and_cursors_are_checked() {
        let p = PageParams::default().page().unwrap();
        assert_eq!((p.limit, p.after), (20, None));
        assert!(
            PageParams {
                limit: Some(0),
                after: None
            }
            .page()
            .is_err()
        );
        assert!(
            PageParams {
                limit: Some(101),
                after: None
            }
            .page()
            .is_err()
        );
        assert!(
            PageParams {
                limit: None,
                after: Some("nope!".into())
            }
            .page()
            .is_err()
        );
        let id = Uuid::now_v7();
        assert_eq!(
            PageParams {
                limit: Some(5),
                after: Some(encode(id))
            }
            .page()
            .unwrap()
            .after,
            Some(id)
        );
    }

    #[test]
    fn a_list_of_short_rows_goes_up_to_a_thousand_and_names_its_own_limit() {
        let asked = |limit| ShortRowsParams { limit, after: None };
        assert_eq!(asked(None).page().unwrap().limit, DEFAULT_LIMIT);
        assert_eq!(asked(Some(1000)).page().unwrap().limit, 1000);
        assert_eq!(asked(None).page_of(Some(&[])).unwrap().limit, MAX_LIMIT);
        let refused = |e: ApiError| match e {
            ApiError::InvalidRequest { message, .. } => message,
            other => panic!("{other:?}"),
        };
        assert_eq!(
            refused(asked(Some(1001)).page().unwrap_err()),
            "`limit` must be between 1 and 1000."
        );
        let long = PageParams {
            limit: Some(101),
            after: None,
        };
        assert_eq!(
            refused(long.page().unwrap_err()),
            "`limit` must be between 1 and 100."
        );
    }

    #[test]
    fn pages_know_whether_more_follow() {
        let page = PageParams {
            limit: Some(2),
            after: None,
        }
        .page()
        .unwrap();
        let ids: Vec<Uuid> = (0..3).map(|_| Uuid::now_v7()).collect();
        let list = List::from_rows(&page, ids.clone(), |u| *u, |u| u);
        assert_eq!(list.data.len(), 2);
        assert!(list.has_more);
        assert_eq!(list.next_cursor.as_deref().and_then(decode), Some(ids[1]));
        let last = List::from_rows(&page, ids[..2].to_vec(), |u| *u, |u| u);
        assert!(!last.has_more);
        assert!(last.next_cursor.is_none());
    }
}
