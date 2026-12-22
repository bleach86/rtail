use memchr::{memchr_iter, memrchr_iter};
use std::{
    collections::VecDeque,
    fs::File,
    io::{self, Read, Seek, Write},
    os::fd::AsFd,
};

use crate::rtail::{constants::CHUNK_SIZE, offset_tail, tail_bytes, tail_file};

pub fn tail_stdin(
    num_lines: u64,
    is_plus_lines: bool,
    num_bytes: Option<u64>,
    is_plus_bytes: bool,
    zero_terminated: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    // A regular file redirected to stdin, read from its start, can be
    // handled like a named file: no need to read all of it
    let mut file = File::from(io::stdin().as_fd().try_clone_to_owned()?);
    if file.metadata()?.is_file() && file.stream_position()? == 0 {
        return match num_bytes {
            Some(n) => tail_bytes(&mut file, n, is_plus_bytes),
            None if is_plus_lines => offset_tail(&mut file, num_lines, zero_terminated),
            None => tail_file(&mut file, num_lines, zero_terminated),
        };
    }
    drop(file);

    let line_terminator: u8 = if zero_terminated { b'\0' } else { b'\n' };
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();

    match num_bytes {
        Some(n) if is_plus_bytes => {
            // +N starts with byte N, counting from 1; +0 is the same as +1
            io::copy(&mut (&mut input).take(n.saturating_sub(1)), &mut io::sink())?;
            io::copy(&mut input, &mut output)?;
        }
        Some(0) => {}
        Some(n) => {
            let chunks = read_last_chunks(&mut input, n, |chunk| chunk.len() as u64)?;
            let total: u64 = chunks.iter().map(|chunk| chunk.len() as u64).sum();
            write_from(&chunks, total.saturating_sub(n), &mut output)?;
        }
        None if is_plus_lines => {
            // Pass start_line - 1 terminators, then copy the rest
            let mut terminators_needed: u64 = num_lines.saturating_sub(1);
            let mut buffer = vec![0; CHUNK_SIZE as usize];
            while terminators_needed > 0 {
                let bytes_read = input.read(&mut buffer)?;
                if bytes_read == 0 {
                    // EOF before start_line: nothing to print
                    return Ok(());
                }
                let chunk = &buffer[..bytes_read];
                let terminators = memchr_iter(line_terminator, chunk).count() as u64;
                if terminators_needed <= terminators {
                    let idx = memchr_iter(line_terminator, chunk)
                        .nth((terminators_needed - 1) as usize)
                        .unwrap();
                    output.write_all(&chunk[idx + 1..])?;
                    break;
                }
                terminators_needed -= terminators;
            }
            io::copy(&mut input, &mut output)?;
        }
        None if num_lines == 0 => {}
        None => {
            // Keep one terminator more than the lines wanted: the one before
            // the first line printed
            let chunks = read_last_chunks(&mut input, num_lines.saturating_add(1), |chunk| {
                memchr_iter(line_terminator, chunk).count() as u64
            })?;

            // A terminator as the last byte ends the last line, so one more is needed
            let mut terminators_needed: u64 = num_lines;
            if chunks.back().and_then(|chunk| chunk.last()) == Some(&line_terminator) {
                terminators_needed = terminators_needed.saturating_add(1);
            }

            let mut chunk_start: u64 = chunks.iter().map(|chunk| chunk.len() as u64).sum();
            let mut line_offset: u64 = 0;
            'chunks: for chunk in chunks.iter().rev() {
                chunk_start -= chunk.len() as u64;
                for idx in memrchr_iter(line_terminator, chunk) {
                    terminators_needed -= 1;
                    if terminators_needed == 0 {
                        line_offset = chunk_start + idx as u64 + 1; // start after terminator
                        break 'chunks;
                    }
                }
            }
            write_from(&chunks, line_offset, &mut output)?;
        }
    }

    output.flush()?;

    Ok(())
}

/// Reads all of `input`, keeping only the newest chunks needed to hold at
/// least `keep` of what `weight` counts in a chunk (bytes or terminators)
fn read_last_chunks(
    input: &mut impl Read,
    keep: u64,
    weight: impl Fn(&[u8]) -> u64,
) -> io::Result<VecDeque<Vec<u8>>> {
    let mut chunks: VecDeque<(Vec<u8>, u64)> = VecDeque::new();
    let mut total: u64 = 0;
    let mut spare: Option<Vec<u8>> = None;

    loop {
        // Reuse a dropped chunk's buffer rather than allocating a new one
        let mut chunk = spare
            .take()
            .unwrap_or_else(|| Vec::with_capacity(CHUNK_SIZE as usize));
        chunk.clear();
        if input.by_ref().take(CHUNK_SIZE).read_to_end(&mut chunk)? == 0 {
            break;
        }

        let chunk_weight = weight(&chunk);
        total += chunk_weight;
        chunks.push_back((chunk, chunk_weight));

        // Drop the oldest chunks once the newer ones hold enough
        while chunks.len() > 1 && total - chunks[0].1 >= keep {
            let (old, old_weight) = chunks.pop_front().unwrap();
            total -= old_weight;
            spare = Some(old);
        }
    }

    Ok(chunks.into_iter().map(|(chunk, _)| chunk).collect())
}

/// Writes the chunks' bytes from offset `start` on
fn write_from(
    chunks: &VecDeque<Vec<u8>>,
    mut start: u64,
    output: &mut impl Write,
) -> io::Result<()> {
    for chunk in chunks {
        let len = chunk.len() as u64;
        if start >= len {
            start -= len;
            continue;
        }
        output.write_all(&chunk[start as usize..])?;
        start = 0;
    }
    Ok(())
}
