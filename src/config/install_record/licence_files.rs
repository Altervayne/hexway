//! The licence files Setup places beside the programs: Hexway's licence, the
//! notice that keeps its names and logos apart from it, and the licences of
//! the components it is built with. The build reads this list too, and Setup
//! carries each file under the name it has at the root of the source.

/// Hexway's licence, for every module too.
pub const LICENCE_FILE: &str = "LICENSE";

/// What the licence does not cover: the names and the logos.
const NOTICE_FILE: &str = "NOTICE";

/// The licences of the components Hexway is built with.
pub const THIRD_PARTY_FILE: &str = "THIRD_PARTY_LICENSES.md";

/// Every licence file, Hexway's licence first.
pub const LICENCE_FILES: [&str; 3] = [LICENCE_FILE, NOTICE_FILE, THIRD_PARTY_FILE];
