//! The search of the way, kept between frames. The window draws up to 144
//! times a second, so the person's folders are read once when the way opens,
//! and what a query found is kept until the query, the list of programs or the
//! scope changes.

use deck_host::programs::Program;

use super::connection::{self, Connection};
use super::find::{Found, PersonFolder, Scope, find_counted, person_folders};
use super::reach::Reach;

/// What the last search was for, and what it found.
#[derive(Debug)]
struct Kept {
    query: String,
    version: u64,
    scope: Scope,
    reach: Reach,
    /// The programs' answers the games among the results came from.
    answers: u64,
    active: Vec<Connection>,
    found: Vec<Found>,
}

/// The folders of the person, and the last search.
#[derive(Debug)]
pub struct Search {
    folders: Vec<PersonFolder>,
    kept: Option<Kept>,
    /// How many searches were made, not how many were kept: a test reads it.
    #[cfg(test)]
    pub made: usize,
}

impl Search {
    /// The search of a way that opens now: the person's folders are read here,
    /// and nowhere else.
    pub fn read() -> Self {
        Self::with_folders(person_folders())
    }

    /// The folders the search reads its results from.
    pub fn folders(&self) -> &[PersonFolder] {
        &self.folders
    }

    /// A search over the folders given.
    pub fn with_folders(folders: Vec<PersonFolder>) -> Self {
        Self {
            folders,
            kept: None,
            #[cfg(test)]
            made: 0,
        }
    }

    /// What `query` finds among `programs` (whose list is at `version`) and the
    /// person's folders. The same query, list and scope give the same results
    /// without a search.
    pub fn found(
        &mut self,
        query: &str,
        programs: &[Program],
        version: u64,
        scope: Scope,
        reach: Reach,
    ) -> &[Found] {
        let query = query.trim();
        let active = connection::active_now();
        let fresh = self.kept.as_ref().is_some_and(|kept| {
            kept.query == query
                && kept.version == version
                && kept.scope == scope
                && kept.reach == reach
                && kept.active == active
                && kept.answers == super::app_pick::answers()
        });
        if !fresh {
            #[cfg(test)]
            {
                self.made += 1;
            }
            let (found, _) = find_counted(query, programs, &self.folders, scope, reach);
            self.kept = Some(Kept {
                query: query.to_string(),
                version,
                scope,
                reach,
                active,
                answers: super::app_pick::answers(),
                found,
            });
        }
        self.kept.as_ref().map_or(&[], |kept| kept.found.as_slice())
    }
}

#[cfg(test)]
#[path = "search_tests.rs"]
mod tests;
