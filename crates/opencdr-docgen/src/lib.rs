//! The generated reference pages (ADR-0003 decision 10; RES-4). `docs/reference/resources.md` and
//! `docs/reference/resources-model.md` are written from their templates and the resource model: every number and formula
//! in them is read from the public policy API (`opencdr_policy::resource`), never typed. The binary `resources_page`
//! prints one page for a template; `make budgets` regenerates both, and the test `res_4_page` checks the committed pages
//! against this same rendering.

mod page;

pub use page::render;
