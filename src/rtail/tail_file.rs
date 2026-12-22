use memchr::memrchr_iter;
use std::{fs::File, os::unix::fs::FileExt};

use crate::rtail::{constants::CHUNK_SIZE, write_out};

pub fn tail_file(
    file: &mut File,
    num_lines: u64,
    zero_terminated: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let file_size: u64 = file.metadata()?.len();
    let line_terminator: u8 = if zero_terminated { b'\0' } else { b'\n' };

    if num_lines == 0 || file_size == 0 {
        // Nothing to print
        return Ok(());
    }

    let mut chunk_buffer: Vec<u8> = vec![0; CHUNK_SIZE as usize];
    let mut pos: u64 = file_size;
    let mut line_offset: u64 = 0;

    // Terminators still to pass, counting back from the end of the file.
    // A terminator as the last byte ends the last line, so one more is needed.
    let mut terminators_needed: u64 = num_lines;

    // Read the file backwards in chunks until we find the required number of lines
    'chunks: while pos > 0 {
        let read_size = CHUNK_SIZE.min(pos);
        pos -= read_size;

        let chunk = &mut chunk_buffer[..read_size as usize];
        file.read_exact_at(chunk, pos)?;

        if pos + read_size == file_size && chunk[chunk.len() - 1] == line_terminator {
            terminators_needed = terminators_needed.saturating_add(1);
        }

        // Stop at the needed terminator instead of scanning the whole chunk
        for idx in memrchr_iter(line_terminator, chunk) {
            terminators_needed -= 1;
            if terminators_needed == 0 {
                line_offset = pos + idx as u64 + 1; // start after terminator
                break 'chunks;
            }
        }
    }

    // Write from line_offset to end of file
    write_out(file, line_offset)?;

    Ok(())
}
