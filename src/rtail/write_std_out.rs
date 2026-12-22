use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
};

pub fn write_out(file: &mut File, start_offset: u64) -> Result<(), Box<dyn std::error::Error>> {
    let file_size: u64 = file.metadata()?.len();

    // Past the end: nothing to print
    if start_offset >= file_size {
        return Ok(());
    }
    file.seek(SeekFrom::Start(start_offset))?;

    // io::copy from a file to stdout lets the kernel move the data
    // (sendfile, splice or copy_file_range) instead of copying it through
    // a buffer here
    std::io::copy(
        &mut file.take(file_size - start_offset),
        &mut std::io::stdout().lock(),
    )?;

    Ok(())
}
