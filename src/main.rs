// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]
use std::process::ExitCode;
pub struct S{pub on:bool}
impl S{
  pub const fn new()->Self{Self{on:false}}
  pub fn start(&mut self)->Result<(),&'static str>{if self.on{return Err("already running");}self.on=true;Ok(())}
  pub fn stop(&mut self)->Result<(),&'static str>{if!self.on{return Err("not running");}self.on=false;Ok(())}
}
fn main()->ExitCode{println!("SigmaOS v0.1.0");ExitCode::SUCCESS}
#[cfg(test)]
mod tests{use super::*;
  #[test]fn start_stop(){let mut s=S::new();assert!(s.start().is_ok());assert!(s.stop().is_ok());}
  #[test]fn double_start_fails(){let mut s=S::new();s.start().unwrap();assert!(s.start().is_err());}
  #[test]fn stop_when_stopped_fails(){let mut s=S::new();assert!(s.stop().is_err());}
}
