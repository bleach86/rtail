use memchr::memchr_iter;
use std::{fs::File, io::Read};

use crate::rtail::{constants::CHUNK_SIZE, write_out};

pub fn offset_tail(
    file: &mut File,
    start_line: u64,
    zero_terminated: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let line_terminator: u8 = if zero_terminated { b'\0' } else { b'\n' };
    let mut buffer = vec![0; CHUNK_SIZE as usize];

    // start_line of 1 or 0 means from the beginning, so no need to search
    let mut terminators_needed: u64 = start_line.saturating_sub(1);
    let mut chunk_start: u64 = 0;

    while terminators_needed > 0 {
        let bytes_read = file.read(&mut buffer)?;
        if bytes_read == 0 {
            // EOF before start_line: nothing to print
            return Ok(());
        }
        let chunk = &buffer[..bytes_read];

        // Count the chunk's terminators in one pass; only look for the
        // position when the needed one is inside this chunk
        let terminators = memchr_iter(line_terminator, chunk).count() as u64;
        if terminators_needed <= terminators {
            let idx = memchr_iter(line_terminator, chunk)
                .nth((terminators_needed - 1) as usize)
                .unwrap();
            write_out(file, chunk_start + idx as u64 + 1)?;
            return Ok(());
        }
        terminators_needed -= terminators;
        chunk_start += bytes_read as u64;
    }

    write_out(file, 0)?;

    Ok(())
}
