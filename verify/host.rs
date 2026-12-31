macro_rules! log { ($($f:tt)*) => { println!($($f)*) }; }
pub(crate) use log;
#[derive(Debug)]
enum Error {
    Refused(&'static str),
    NotFound,
}
type Result<T> = std::result::Result<T, Error>;
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct ScriptHandle([u64; 2]);
impl ScriptHandle {
    fn is_none(self) -> bool {
        self.0[0] == 0
    }
}
mod commands {
    use super::*;
    pub struct Args(pub Vec<u64>);
    impl Args {
        pub fn new() -> Self {
            Self(vec![])
        }
        pub fn handle(&mut self, h: ScriptHandle) -> &mut Self {
            self.0.extend(h.0);
            self
        }
        pub fn u32(&mut self, v: u32) -> &mut Self {
            self.0.push(v as u64);
            self
        }
        pub fn bool(&mut self, v: bool) -> &mut Self {
            self.u32(v as u32)
        }
        pub fn ptr<T>(&mut self, p: *const T) -> &mut Self {
            self.0.push(p as u64);
            self
        }
    }
}
struct Reply(u32);
impl Reply {
    fn u32(&self) -> u32 {
        self.0
    }
    fn bool(&self) -> bool {
        self.0 != 0
    }
}
