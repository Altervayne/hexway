//! The Windows account as Hexway reads it, memory only: the worker's read
//! (`account_reading`) and the rules that make what Start shows of it
//! (`account_view`); what a change to the person's own name and picture
//! writes (`account_writes`); and the steps the account's picker made
//! (`picker_steps`).

// Submodules.
mod account_reading;
mod account_view;
mod account_writes;
mod picker_steps;

pub(in crate::app) use account_reading::{AccountAsk, AccountReading, read_account};
pub(in crate::app) use account_view::{WindowsAccount, account_view, halves_to_read, merged_name, picture_after};
pub(in crate::app) use account_writes::{alias_write, picture_operations};
pub(in crate::app) use picker_steps::PickerSteps;
