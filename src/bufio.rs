use crate::errno::Errno;
use crate::io::{self, Fd};

pub struct BufReader<const N: usize> {
    fd: Fd,
    buf: [u8; N],
    start: usize,
    end: usize,
}

impl<const N: usize> BufReader<N> {
    pub const fn new(fd: Fd) -> BufReader<N> {
        BufReader {
            fd,
            buf: [0; N],
            start: 0,
            end: 0,
        }
    }

    pub fn fd(&self) -> Fd {
        self.fd
    }

    pub fn buffered(&self) -> &[u8] {
        &self.buf[self.start..self.end]
    }

    pub fn consume(&mut self, n: usize) {
        let n = n.min(self.end - self.start);
        self.start += n;
        if self.start == self.end {
            self.start = 0;
            self.end = 0;
        }
    }

    fn fill(&mut self) -> Result<usize, Errno> {
        if self.start == self.end && self.end == self.buf.len() {
            self.start = 0;
            self.end = 0;
        } else if self.end < self.buf.len() && self.start > 0 {
            self.buf.copy_within(self.start..self.end, 0);
            self.end -= self.start;
            self.start = 0;
        }
        let n = io::retry_eintr(|| io::read(self.fd, &mut self.buf[self.end..]))?;
        self.end += n;
        Ok(n)
    }

    pub fn read(&mut self, out: &mut [u8]) -> Result<usize, Errno> {
        if out.is_empty() {
            return Ok(0);
        }
        if self.start == self.end && out.len() >= self.buf.len() {
            return io::retry_eintr(|| io::read(self.fd, out));
        }
        if self.start == self.end {
            let n = self.fill()?;
            if n == 0 {
                return Ok(0);
            }
        }
        let avail = self.end - self.start;
        let n = avail.min(out.len());
        out[..n].copy_from_slice(&self.buf[self.start..self.start + n]);
        self.consume(n);
        Ok(n)
    }

    pub fn read_exact(&mut self, out: &mut [u8]) -> Result<usize, Errno> {
        let mut tot = 0;
        while tot < out.len() {
            let n = self.read(&mut out[tot..])?;
            if n == 0 {
                break;
            }
            tot += n;
        }
        Ok(tot)
    }

    pub fn read_until(&mut self, delim: u8, out: &mut [u8]) -> Result<usize, Errno> {
        let mut tot = 0;
        loop {
            if self.start == self.end {
                let n = self.fill()?;
                if n == 0 {
                    return Ok(tot);
                }
            }
            let chunk = &self.buf[self.start..self.end];
            let (stop, found) = match chunk.iter().position(|&c| c == delim) {
                Some(p) => (p + 1, true),
                None => (chunk.len(), false),
            };
            let left = out.len() - tot;
            let n = stop.min(left);
            out[tot..tot + n].copy_from_slice(&chunk[..n]);
            self.consume(stop);
            tot += n;
            if found {
                return Ok(tot);
            }
        }
    }

    pub fn read_line(&mut self, out: &mut [u8]) -> Result<usize, Errno> {
        self.read_until(b'\n', out)
    }

    pub fn read_u8(&mut self) -> Result<Option<u8>, Errno> {
        let mut b = [0u8; 1];
        let n = self.read(&mut b)?;
        if n == 0 { Ok(None) } else { Ok(Some(b[0])) }
    }

    pub fn discard_line(&mut self) -> Result<usize, Errno> {
        let mut sink = [0u8; 64];
        let mut tot = 0;
        loop {
            let n = self.read_until(b'\n', &mut sink)?;
            tot += n;
            if n == 0 || sink[n - 1] == b'\n' {
                return Ok(tot);
            }
        }
    }
}

pub struct LineWriter<const N: usize> {
    fd: Fd,
    buf: [u8; N],
    len: usize,
}

impl<const N: usize> LineWriter<N> {
    pub const fn new(fd: Fd) -> LineWriter<N> {
        LineWriter {
            fd,
            buf: [0; N],
            len: 0,
        }
    }

    pub fn fd(&self) -> Fd {
        self.fd
    }

    pub fn flush(&mut self) -> Result<(), Errno> {
        if self.len > 0 {
            io::write_all(self.fd, &self.buf[..self.len])?;
            self.len = 0;
        }
        Ok(())
    }

    pub fn write(&mut self, mut data: &[u8]) -> Result<usize, Errno> {
        let start_len = data.len();
        while !data.is_empty() {
            let nl = match data.iter().position(|&c| c == b'\n') {
                Some(p) => p + 1,
                None => data.len(),
            };
            let line = &data[..nl];
            data = &data[nl..];
            if self.len + line.len() > self.buf.len() {
                self.flush()?;
            }
            if line.len() > self.buf.len() {
                io::write_all(self.fd, line)?;
            } else {
                self.buf[self.len..self.len + line.len()].copy_from_slice(line);
                self.len += line.len();
                if line.ends_with(b"\n") {
                    self.flush()?;
                }
            }
        }
        Ok(start_len)
    }

    pub fn write_line(&mut self, line: &[u8]) -> Result<(), Errno> {
        self.write(line)?;
        self.write(b"\n")?;
        Ok(())
    }
}
