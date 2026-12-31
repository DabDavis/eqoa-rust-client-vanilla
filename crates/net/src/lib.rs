//! The client above DRDP, ported from the decomp: the Station login
//! (`auth`), `VIMemStream`'s encodings (`stream`), and `VIClient`'s session
//! from the server list to standing in the world (`session`); a server's
//! name to its address (`addr`).

pub mod addr;
pub mod auth;
pub mod buffs;
pub mod cape;
pub mod classlabel;
pub mod creation;
pub mod craps;
pub mod decor;
pub mod party;
pub mod dump;
pub mod dyepick;
pub mod entity;
pub mod hardcore;
pub mod headmarks;
pub mod hidelook;
pub mod itemlink;
pub mod mercwin;
pub mod mercmenu;
pub mod mobdetails;
pub mod npctint;
pub mod petdye;
pub mod raceopts;
pub mod raid;
pub mod readycheck;
pub mod selectinfo;
pub mod serverworlds;
pub mod session;
pub mod statfig;
pub mod stream;
pub mod weather;
