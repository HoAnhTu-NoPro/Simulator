//! AxisSim answers an EtherCAT master as a chain of CiA 402 servo drives. Each
//! drive moves its own linear axis, driven by the PLC or from the panel. Two
//! axes, or the three of a robot, can also move together along lines and arcs,
//! and so can the tool of an arm with six joints. A palletizer and a pick and
//! place machine have sensors and valves as well, and so have the machines in
//! `cell`.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod arm;
mod cell;
mod config;
mod device;
mod drive;
mod esc;
mod group;
mod gui;
mod link;
mod od;
mod pallet;
mod path;
mod pick;
mod remote;
mod sii;
mod station;

use config::{Config, Function};
use parking_lot::Mutex;
use std::process::ExitCode;
use std::sync::Arc;

const USAGE: &str = "axissim [--config FILE] [--adapter ID] [--function single|pair|robot|arm|pallet|pick|sorter|storage|filler|saw|wrapper] [--headless | --list | --test N | --esi FILE | --codesys FOLDER]";

fn main() -> ExitCode {
    link::prepare_process();
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let mut path = config::beside_exe("axissim.json");
    let (mut adapter, mut headless, mut test, mut function) = (None, false, None, None);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut value = || args.next().ok_or(USAGE.to_string());
        match a.as_str() {
            "--config" => path = value()?.into(),
            "--adapter" => adapter = Some(value()?),
            "--function" => {
                let name = value()?;
                function = Some(Function::ALL.into_iter().find(|f| f.id() == name).ok_or(USAGE)?);
            }
            "--headless" => headless = true,
            "--test" => test = Some(value()?.parse::<usize>().map_err(|_| USAGE)?),
            "--esi" => return std::fs::write(value()?, sii::esi()).map_err(|e| e.to_string()),
            // The parts of the CODESYS samples that follow from the tables.
            "--codesys" => return cell::write_codesys(value()?.as_ref()).map_err(|e| e.to_string()),
            "--list" => {
                for a in link::adapters()? {
                    println!("{}\t{}", a.id, a.name);
                }
                return Ok(());
            }
            _ => return Err(USAGE.into()),
        }
    }
    let loaded = Config::load(&path);
    if test.is_some() || headless {
        let mut cfg = loaded?;
        if let Some(a) = adapter {
            cfg.adapter = a;
        }
        if let Some(n) = test {
            println!("{:?}", link::test_link(&cfg.adapter, n)?);
            return Ok(());
        }
        let function = function.unwrap_or(cfg.last);
        let setup = cfg.setup(function);
        let bus = Arc::new(Mutex::new(esc::Bus::open(function, setup)));
        let engine = link::Engine::start(bus, cfg.adapter);
        loop {
            std::thread::sleep(std::time::Duration::from_secs(1));
            if let Some(e) = engine.error() {
                return Err(e);
            }
        }
    }
    // A damaged file is reported in the window.
    let (mut cfg, problem) = match loaded {
        Ok(c) => (c, None),
        Err(e) => (Config::default(), Some(e)),
    };
    if let Some(a) = adapter {
        cfg.adapter = a;
    }
    gui::run(cfg, path, function, problem)
}
