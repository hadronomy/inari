//! Answers the four questions of docs/connectivity/security.md#prove-this-first.
//!
//! `probe list`                     finds each USB printer, its ID, and its status
//! `probe print <receipt> <secs>`   writes one receipt and cancels it at the deadline
//! `probe watch <secs>`             prints each change of the status byte
//! `probe reset`                    asks the printer to drop an unfinished receipt

#[cfg(windows)]
mod usbprint;

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments
        .iter()
        .map(String::as_str)
        .collect();
    match commands::run(&arguments) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            println!("result=error reason=\"{error}\"");
            std::process::ExitCode::FAILURE
        },
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("This program tests a Windows driver.");
}

#[cfg(windows)]
mod commands {
    use std::io;
    use std::time::{Duration, Instant};

    use crate::usbprint::{self, Printer, Write};

    /// The bytes that the Python Agent sends today for the two test receipts.
    const INARI: &[u8] = include_bytes!("../receipts/inari.escpos");
    const MIZONA: &[u8] = include_bytes!("../receipts/mizona.escpos");

    /// Small enough to show where a write stopped.
    const CHUNK: usize = 16 * 1024;

    pub fn run(arguments: &[&str]) -> io::Result<()> {
        match arguments {
            ["list"] => list(),
            ["print", receipt, seconds] => print(receipt, parse(seconds)?),
            ["watch", seconds] => watch(parse(seconds)?),
            ["reset"] => {
                only_printer()?.soft_reset()?;
                println!("result=reset");
                Ok(())
            },
            _ => Err(io::Error::other("use: list | print inari|mizona SECS | watch SECS | reset")),
        }
    }

    fn parse(seconds: &str) -> io::Result<Duration> {
        seconds
            .parse()
            .map(Duration::from_secs)
            .map_err(io::Error::other)
    }

    fn list() -> io::Result<()> {
        let paths = usbprint::paths()?;
        println!("printers={}", paths.len());
        for path in paths {
            println!("path={path}");
            match Printer::open(&path) {
                Ok(printer) => {
                    println!("open=yes");
                    println!("id={:?}", printer.id());
                    report_status(&printer);
                },
                Err(error) => println!("open=no reason=\"{error}\""),
            }
        }
        Ok(())
    }

    fn print(receipt: &str, deadline: Duration) -> io::Result<()> {
        let bytes = match receipt {
            "inari" => INARI,
            "mizona" => MIZONA,
            _ => return Err(io::Error::other("the receipts are inari and mizona")),
        };
        let printer = only_printer()?;
        report_status(&printer);
        let start = Instant::now();
        let mut written = 0;
        for chunk in bytes.chunks(CHUNK) {
            let left = deadline.saturating_sub(start.elapsed());
            match printer.write(chunk, left)? {
                Write::Done(count) if count == chunk.len() => written += count,
                Write::Done(count) => {
                    written += count;
                    println!("result=short written={written} total={}", bytes.len());
                    return Ok(());
                },
                // The third question: does Windows give the buffer back?
                Write::Cancelled { count, after } => {
                    written += count;
                    println!(
                        "result=cancelled written={written} total={} cancel_ms={}",
                        bytes.len(),
                        after.as_millis()
                    );
                    report_status(&printer);
                    return Ok(());
                },
            }
        }
        println!("result=written total={written} ms={}", start.elapsed().as_millis());
        report_status(&printer);
        Ok(())
    }

    fn watch(duration: Duration) -> io::Result<()> {
        let printer = only_printer()?;
        let start = Instant::now();
        let mut last = None;
        while start.elapsed() < duration {
            let now = printer
                .status()
                .map_err(|error| error.to_string());
            if last.as_ref() != Some(&now) {
                print!("at_ms={} ", start.elapsed().as_millis());
                report_status(&printer);
                last = Some(now);
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        println!("result=watched");
        Ok(())
    }

    fn only_printer() -> io::Result<Printer> {
        let paths = usbprint::paths()?;
        let [path] = paths.as_slice() else {
            return Err(io::Error::other(format!(
                "expected one USB printer, found {}",
                paths.len()
            )));
        };
        Printer::open(path)
    }

    fn report_status(printer: &Printer) {
        match printer.status() {
            // The bits of the USB printer class: 0x20 paper empty, 0x10 selected, 0x08 no error.
            Ok(status) => println!(
                "status=0x{status:02x} no_paper={} selected={} error={}",
                status & 0x20 != 0,
                status & 0x10 != 0,
                status & 0x08 == 0
            ),
            Err(error) => println!("status=unknown reason=\"{error}\""),
        }
    }
}
