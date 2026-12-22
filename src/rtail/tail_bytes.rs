use std::fs::File;

use crate::rtail::write_out;

pub fn tail_bytes(
    file: &mut File,
    num_bytes: u64,
    is_plus: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let file_size: u64 = file.metadata()?.len();
    let start_pos: u64 = if is_plus {
        // +N starts with byte N, counting from 1; +0 is the same as +1
        num_bytes.saturating_sub(1)
    } else {
        file_size.saturating_sub(num_bytes)
    };

    // Read and print the rest of the file from the start_offset
    write_out(file, start_pos)?;

    Ok(())
}
