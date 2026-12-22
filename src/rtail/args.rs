use std::{env, ffi::OsString, os::unix::ffi::OsStrExt, process};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const HELP: &str = "\
Print the last part of files to standard output.

Usage: rtail [OPTIONS] [FILENAME]...

Options:
  -n, --lines <NUM>      Output the last NUM lines, or use -n +NUM to output
                         starting with line NUM of each file [default: 10]
  -c, --bytes <NUM>      Output the last NUM bytes, or use -c +NUM to output
                         starting with byte NUM of each file
  -f, --follow           Follow the file for new lines
      --pid <PID>        Use with -f, terminate after process ID, PID dies
      --follow-name      Follow by file name (handle log rotation)
  -z, --zero-terminated  The line delimiter is NUL, not newline
  -v, --verbose          Always output headers giving file names
  -q, --quiet, --silent  Do not output headers giving file names
  -h, --help             Print help
  -V, --version          Print version

As in GNU tail, -NUM or +NUM as the only option, followed by at most one
file, is the same as -n NUM or -n +NUM. A c after NUM counts bytes instead,
b counts 512-byte blocks, and f follows.

Examples:
  rtail -n 20 file.txt
  rtail -20 file.txt
  rtail -f -n +10 logfile.log
";

#[derive(Debug)]
pub struct Args {
    pub filename: Option<Vec<String>>,
    pub num_lines: String,
    pub bytes: Option<String>,
    pub follow: bool,
    pub terminate_after_pid: Option<i32>,
    pub follow_name: bool,
    pub zero_terminated: bool,
    pub verbose: bool,
    pub quiet: bool,
}

impl Args {
    /// Parses the command line. Prints help, the version or an error and
    /// exits where those are asked for or the command line is wrong.
    pub fn parse() -> Args {
        match Self::parse_from(env::args_os().skip(1).collect()) {
            Ok(args) => args,
            Err(e) => {
                eprintln!("rtail: {}\nTry 'rtail --help' for more information.", e);
                process::exit(1);
            }
        }
    }

    fn parse_from(args: Vec<OsString>) -> Result<Args, lexopt::Error> {
        use lexopt::prelude::*;

        let args = rewrite_obsolete(&args)?.unwrap_or(args);
        let mut parser = lexopt::Parser::from_args(args);

        let mut filename: Vec<String> = Vec::new();
        let mut num_lines = String::from("10");
        let mut bytes = None;
        let mut follow = false;
        let mut terminate_after_pid = None;
        let mut follow_name = false;
        let mut zero_terminated = false;
        let mut verbose = false;
        let mut quiet = false;

        while let Some(arg) = parser.next()? {
            match arg {
                Short('n') | Long("lines") => num_lines = parser.value()?.string()?,
                Short('c') | Long("bytes") => bytes = Some(parser.value()?.string()?),
                Short('f') | Long("follow") => follow = true,
                Long("pid") => terminate_after_pid = Some(parser.value()?.parse()?),
                Long("follow-name") => follow_name = true,
                Short('z') | Long("zero-terminated") => zero_terminated = true,
                Short('v') | Long("verbose") => verbose = true,
                Short('q') | Long("quiet") | Long("silent") => quiet = true,
                Short('h') | Long("help") => {
                    print!("{}", HELP);
                    process::exit(0);
                }
                Short('V') | Long("version") => {
                    println!("rtail {}", VERSION);
                    process::exit(0);
                }
                Value(value) => filename.push(value.string()?),
                _ => return Err(arg.unexpected()),
            }
        }

        if follow && follow_name {
            return Err("--follow cannot be used with --follow-name".into());
        }
        if terminate_after_pid.is_some() && !(follow || follow_name) {
            return Err("--pid needs --follow or --follow-name".into());
        }

        Ok(Args {
            filename: (!filename.is_empty()).then_some(filename),
            num_lines,
            bytes,
            follow,
            terminate_after_pid,
            follow_name,
            zero_terminated,
            verbose,
            quiet,
        })
    }
}

/// GNU tail's obsolete form, ported from parse_obsolete_option in its tail.c:
/// one option -NUM[bcl][f] or +NUM[bcl][f], followed by at most one file.
/// Returns the command line rewritten into the standard options, or None
/// when it isn't in that form.
fn rewrite_obsolete(args: &[OsString]) -> Result<Option<Vec<OsString>>, String> {
    // Watch out for "-" and "--", which may have special meaning
    let in_form = match args {
        [_] => true,
        [_, second] => {
            second == "--" || !(second.as_bytes().first() == Some(&b'-') && second.len() > 1)
        }
        [_, second, _] => second == "--",
        _ => false,
    };
    if !in_form {
        return Ok(None);
    }
    let Some(option) = args[0].to_str() else {
        return Ok(None);
    };

    let (from_start, rest) = match option.as_bytes().first() {
        Some(b'+') => (true, &option[1..]),
        // "-" is standard input and "-c" needs an option argument
        Some(b'-') if option != "-" && option != "-c" => (false, &option[1..]),
        _ => return Ok(None),
    };

    let digits_end = rest
        .bytes()
        .position(|b| !b.is_ascii_digit())
        .unwrap_or(rest.len());
    let (digits, mut suffix) = rest.split_at(digits_end);

    let (count_bytes, multiplier) = match suffix.as_bytes().first() {
        Some(b'b') => (true, 512),
        Some(b'c') => (true, 1),
        _ => (false, 1),
    };
    if matches!(suffix.as_bytes().first(), Some(b'b' | b'c' | b'l')) {
        suffix = &suffix[1..];
    }
    let follow = suffix == "f";
    if !(suffix.is_empty() || follow) {
        return Ok(None);
    }

    let invalid = || format!("invalid number '{}'", option);
    let count: u64 = if digits.is_empty() {
        10
    } else {
        digits.parse().map_err(|_| invalid())?
    };
    let count = count.checked_mul(multiplier).ok_or_else(invalid)?;

    let mut rewritten: Vec<OsString> = vec![
        if count_bytes { "-c" } else { "-n" }.into(),
        format!("{}{}", if from_start { "+" } else { "" }, count).into(),
    ];
    if follow {
        rewritten.push("-f".into());
    }
    rewritten.extend_from_slice(&args[1..]);

    Ok(Some(rewritten))
}
