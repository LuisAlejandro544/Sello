//! Lector y escritor de bits (orden LSB-first) usado por Golomb-Rice y RLE0.

/// Escritor incremental de bits en un buffer de bytes.
pub struct BitWriter {
    buf: Vec<u8>,
    cur: u64,
    bits: u32,
}

impl BitWriter {
    pub fn with_capacity(bytes: usize) -> Self {
        Self {
            buf: Vec::with_capacity(bytes),
            cur: 0,
            bits: 0,
        }
    }

    /// Escribe un único bit (`0` o `1`).
    #[inline]
    pub fn write_bit(&mut self, bit: u32) {
        self.write_bits(bit & 1, 1);
    }

    /// Escribe los `n` bits menos significativos de `value` (`1..=32`).
    #[inline]
    pub fn write_bits(&mut self, value: u32, n: u32) {
        if n == 0 {
            return;
        }
        let mask = if n == 32 { u32::MAX } else { (1u32 << n) - 1 };
        self.cur |= ((value & mask) as u64) << self.bits;
        self.bits += n;
        while self.bits >= 8 {
            self.buf.push((self.cur & 0xFF) as u8);
            self.cur >>= 8;
            self.bits -= 8;
        }
    }

    /// Vacía el último byte parcial rellenando con ceros y devuelve el buffer.
    pub fn finish(mut self) -> Vec<u8> {
        if self.bits > 0 {
            self.buf.push((self.cur & 0xFF) as u8);
        }
        self.buf
    }
}

/// Lector secuencial de bits (orden LSB-first).
pub struct BitReader<'a> {
    buf: &'a [u8],
    pos: usize,
    cur: u64,
    bits: u32,
}

impl<'a> BitReader<'a> {
    pub fn new(buf: &'a [u8]) -> Self {
        Self {
            buf,
            pos: 0,
            cur: 0,
            bits: 0,
        }
    }

    #[inline]
    fn refill(&mut self) {
        while self.bits <= 56 && self.pos < self.buf.len() {
            self.cur |= (self.buf[self.pos] as u64) << self.bits;
            self.pos += 1;
            self.bits += 8;
        }
    }

    /// Lee un único bit.
    #[inline]
    pub fn read_bit(&mut self) -> Result<u32, String> {
        self.read_bits(1)
    }

    /// Lee `n` bits (`0..=32`). Devuelve error si el flujo está truncado.
    #[inline]
    pub fn read_bits(&mut self, n: u32) -> Result<u32, String> {
        if n == 0 {
            return Ok(0);
        }
        if self.bits < n {
            self.refill();
            if self.bits < n {
                return Err("Flujo de bits truncado al decodificar".into());
            }
        }
        let mask = if n == 32 { u64::MAX } else { (1u64 << n) - 1 };
        let val = (self.cur & mask) as u32;
        self.cur >>= n;
        self.bits -= n;
        Ok(val)
    }
}
