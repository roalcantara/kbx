//! The kbx engine.
//!
//! Shortcuts, the five sources they are read from, which can be active together, what clashes, free keys and the plan
//! of moves. It has no UI dependency; the `domain-purity` hk step fails any change that gives it one.
//!
//! Read a source, judge its shortcuts, then find one by its keys:
//!
//! ```
//! use kbx_domain::board::{Board, Status};
//! use kbx_domain::contexts::Contexts;
//! use kbx_domain::find::Query;
//! use kbx_domain::plan::Plan;
//! use kbx_domain::read::ghostty;
//!
//! let read = ghostty::read("keybind = super+t=new_tab\nkeybind = super+w=close_surface\n");
//! let board = Board::new(read.shortcuts, Contexts::default(), &Plan::default(), Some("Ghostty"));
//! let query = Query::parse("cmd t");
//! let found: Vec<_> = board.entries().iter().filter(|entry| query.matches(entry)).collect();
//!
//! assert_eq!(found.len(), 1);
//! assert_eq!(found[0].shortcut.keys.pretty(), "⌘ T");
//! assert!(!found[0].has(Status::ClashesHere));
//! ```

#![warn(missing_docs)]

pub mod board;
pub mod contexts;
pub mod find;
pub mod free;
pub mod keys;
pub mod merge;
pub mod outline;
pub mod plan;
pub mod read;
pub mod scan;
pub mod shortcut;
pub mod yaml;
