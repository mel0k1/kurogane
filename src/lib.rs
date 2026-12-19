#![no_std]

pub mod bufio;
pub mod cstr;
pub mod dirent;
pub mod dns;
pub mod env;
pub mod epoll;
pub mod errno;
pub mod eventfd;
pub mod fmt;
pub mod fs;
pub mod futex;
pub mod io;
pub mod jmp;
pub mod mem;
pub mod net;
pub mod netdb;
pub mod netlink;
pub mod path;
pub mod posix;
pub mod process;
pub mod pthread;
pub mod pwd;
pub mod rand;
pub mod signal;
pub mod signalfd;
pub mod stat;
pub mod stdio;
pub mod sync;
pub mod sys;
pub mod termios;
pub mod thread;
pub mod time;
pub mod timerfd;
pub mod tzif;
pub mod uname;

pub const VERSION: &str = "0.7.0";
