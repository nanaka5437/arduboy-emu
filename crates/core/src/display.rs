//! SSD1306 128×64 monochrome OLED display controller emulation.
//!
//! Processes command and data bytes received over SPI to maintain an internal
//! VRAM that is rendered to an RGBA framebuffer. Supports horizontal and
//! vertical addressing modes, column/page address windowing, and the
//! display-on/off command set used by the Arduboy2 library.

use crate::{SCREEN_HEIGHT, SCREEN_WIDTH};

const FB_SIZE: usize = SCREEN_WIDTH * SCREEN_HEIGHT * 4; // RGBA

/// SSD1306 128x64 monochrome OLED display controller
#[derive(Clone)]
pub struct Ssd1306 {
    /// Rendered 128×64 image as RGBA bytes (row-major, 4 bytes per pixel).
    pub framebuffer: [u8; FB_SIZE],
    /// Internal 128×8-page GDDRAM (1 bit per pixel)
    vram: [u8; SCREEN_WIDTH * 8],
    /// Memory addressing mode (0=Horizontal, 1=Vertical, 2=Page)
    addr_mode: u8,
    /// True after explicit Display Off (0xAE) until Display On (0xAF)
    blanked: bool,
    /// Current column pointer
    col: u8,
    /// Current page pointer (each page = 8 rows)
    page: u8,
    /// Column address range
    col_start: u8,
    col_end: u8,
    /// Page address range
    page_start: u8,
    page_end: u8,
    /// Display inversion
    inverted: bool,
    /// Display on/off
    display_on: bool,
    /// Contrast level (0x00–0xFF, default 0x7F)
    pub contrast: u8,
    /// Whether framebuffer has been updated
    pub dirty: bool,
    /// Debug: command bytes received this frame
    pub dbg_cmd_count: u32,
    /// Debug: data bytes received this frame
    pub dbg_data_count: u32,
    /// Multi-byte command state
    cmd_state: CmdState,
    /// Number of remaining parameter bytes to ignore
    cmd_skip: u8,
}

#[derive(Debug, Clone, Copy)]
enum CmdState {
    Ready,
    SetColStart,
    SetColEnd,
    SetPageStart,
    SetPageEnd,
    SetContrast,
    SetAddrMode,
}

impl Ssd1306 {
    /// Create a display controller with a cleared framebuffer and default state.
    pub fn new() -> Self {
        Ssd1306 {
            framebuffer: [0; FB_SIZE],
            vram: [0; SCREEN_WIDTH * 8],
            addr_mode: 0,
            blanked: false,
            col: 0,
            page: 0,
            col_start: 0,
            col_end: 127,
            page_start: 0,
            page_end: 7,
            inverted: false,
            display_on: false,
            contrast: 0xCF, // SSD1306 default
            dirty: false,
            cmd_state: CmdState::Ready,
            cmd_skip: 0,
            dbg_cmd_count: 0,
            dbg_data_count: 0,
        }
    }

    /// Receive a command byte (DC pin low)
    pub fn receive_command(&mut self, byte: u8) {
        self.dbg_cmd_count += 1;
        // If we're skipping parameter bytes from a previous command
        if self.cmd_skip > 0 {
            self.cmd_skip -= 1;
            return;
        }

        match self.cmd_state {
            CmdState::SetColStart => {
                self.col_start = byte.min(127);
                self.col = self.col_start;
                self.cmd_state = CmdState::SetColEnd;
                return;
            }
            CmdState::SetColEnd => {
                self.col_end = byte.min(127);
                self.cmd_state = CmdState::Ready;
                return;
            }
            CmdState::SetPageStart => {
                self.page_start = byte.min(7);
                self.page = self.page_start;
                self.cmd_state = CmdState::SetPageEnd;
                return;
            }
            CmdState::SetPageEnd => {
                self.page_end = byte.min(7);
                self.cmd_state = CmdState::Ready;
                return;
            }
            CmdState::SetContrast => {
                self.contrast = byte;
                self.cmd_state = CmdState::Ready;
                self.rerender_from_vram();
                return;
            }
            CmdState::SetAddrMode => {
                self.addr_mode = byte & 0x03;
                self.cmd_state = CmdState::Ready;
                return;
            }
            CmdState::Ready => {}
        }

        match byte {
            0x21 => {
                // Set column address (2 more bytes follow)
                self.cmd_state = CmdState::SetColStart;
            }
            0x22 => {
                // Set page address (2 more bytes follow)
                self.cmd_state = CmdState::SetPageStart;
            }
            0xAE => {
                self.display_on = false;
                self.blanked = true;
                self.rerender_from_vram();
            }
            0xAF => {
                self.display_on = true;
                self.blanked = false;
                self.rerender_from_vram();
            }
            0xA6 => {
                self.inverted = false;
                self.rerender_from_vram();
            }
            0xA7 => {
                self.inverted = true;
                self.rerender_from_vram();
            }
            // Set contrast (next byte is contrast value)
            0x81 => {
                self.cmd_state = CmdState::SetContrast;
            }
            // Set memory addressing mode (0=Horizontal, 1=Vertical, 2=Page)
            0x20 => {
                self.cmd_state = CmdState::SetAddrMode;
            }
            // Hardware scroll setup commands (skip parameter bytes)
            0x26 | 0x27 => {
                self.cmd_skip = 6;
            }
            0x29 | 0x2A => {
                self.cmd_skip = 5;
            }
            0xA3 => {
                self.cmd_skip = 2;
            }
            // Commands that take 1 parameter byte (skip next byte)
            0xA8 | // Set multiplex ratio
            0xD3 | // Set display offset
            0xD5 | // Set display clock divide
            0xD9 | // Set pre-charge period
            0xDA | // Set COM pins hardware config
            0xDB | // Set VCOMH deselect level
            0x8D   // Charge pump setting
            => {
                self.cmd_skip = 1;
            }
            // Page addressing column/page commands
            0x00..=0x0F => {
                self.col = (self.col & 0x70) | (byte & 0x0F);
            }
            0x10..=0x1F => {
                self.col = ((byte & 0x07) << 4) | (self.col & 0x0F);
            }
            0xB0..=0xB7 => {
                self.page = byte & 0x07;
            }
            0x40..=0x7F => {} // Set display start line
            0xA0 | 0xA1 => {} // Segment re-map
            0xA4 | 0xA5 => {} // Display on/resume from GDDRAM
            0xC0 | 0xC8 => {} // COM output scan direction
            0xE3 => {}        // NOP
            _ => {
                // Unknown command, ignore
            }
        }
    }

    /// Receive a data byte (DC pin high)
    pub fn receive_data(&mut self, byte: u8) {
        self.dbg_data_count += 1;
        let x = self.col as usize;
        let page = self.page as usize;

        if x < SCREEN_WIDTH && page < 8 {
            self.vram[page * SCREEN_WIDTH + x] = byte;
            self.render_column_byte(x, page, byte);
            self.dirty = true;
        }

        // Advance cursor according to memory addressing mode
        match self.addr_mode {
            1 => {
                // Vertical addressing
                self.page = self.page.wrapping_add(1);
                if self.page > self.page_end || self.page >= 8 {
                    self.page = self.page_start;
                    self.col = self.col.wrapping_add(1);
                    if self.col > self.col_end || self.col >= SCREEN_WIDTH as u8 {
                        self.col = self.col_start;
                    }
                }
            }
            2 => {
                // Page addressing (wraps column within current page)
                self.col = self.col.wrapping_add(1);
                if self.col >= SCREEN_WIDTH as u8 {
                    self.col = 0;
                }
            }
            _ => {
                // Horizontal addressing (default)
                self.col = self.col.wrapping_add(1);
                if self.col > self.col_end || self.col >= SCREEN_WIDTH as u8 {
                    self.col = self.col_start;
                    self.page = self.page.wrapping_add(1);
                    if self.page > self.page_end || self.page >= 8 {
                        self.page = self.page_start;
                    }
                }
            }
        }
    }

    /// Render a single GDDRAM byte at (x, page) into the RGBA framebuffer.
    fn render_column_byte(&mut self, x: usize, page: usize, byte: u8) {
        let bright = if self.blanked { 0 } else { self.contrast };
        for bit in 0..8u8 {
            let pixel_on = !self.blanked && ((((byte >> bit) & 1) != 0) ^ self.inverted);
            let y = page * 8 + bit as usize;
            if y < SCREEN_HEIGHT {
                let offset = (y * SCREEN_WIDTH + x) * 4;
                let v = if pixel_on { bright } else { 0 };
                self.framebuffer[offset] = v;
                self.framebuffer[offset + 1] = v;
                self.framebuffer[offset + 2] = v;
                self.framebuffer[offset + 3] = 0xFF;
            }
        }
    }

    /// Re-render the entire RGBA framebuffer from internal GDDRAM.
    fn rerender_from_vram(&mut self) {
        for page in 0..8 {
            for x in 0..SCREEN_WIDTH {
                let byte = self.vram[page * SCREEN_WIDTH + x];
                self.render_column_byte(x, page, byte);
            }
        }
        self.dirty = true;
    }

    /// Reset per-frame debug counters
    pub fn dbg_reset_counters(&mut self) {
        self.dbg_cmd_count = 0;
        self.dbg_data_count = 0;
    }

    /// Convert framebuffer to u32 pixel array (0xRRGGBB format for minifb)
    pub fn as_pixel_buffer(&self) -> Vec<u32> {
        let mut pixels = vec![0u32; SCREEN_WIDTH * SCREEN_HEIGHT];
        for i in 0..pixels.len() {
            let r = self.framebuffer[i * 4] as u32;
            let g = self.framebuffer[i * 4 + 1] as u32;
            let b = self.framebuffer[i * 4 + 2] as u32;
            pixels[i] = (r << 16) | (g << 8) | b;
        }
        pixels
    }

    /// Capture state for save state.
    pub fn save_state(&self) -> crate::savestate::Ssd1306State {
        crate::savestate::Ssd1306State {
            framebuffer: self.framebuffer.to_vec(),
            col: self.col,
            page: self.page,
            col_start: self.col_start,
            col_end: self.col_end,
            page_start: self.page_start,
            page_end: self.page_end,
            inverted: self.inverted,
            display_on: self.display_on,
            contrast: self.contrast,
        }
    }

    /// Capture the state that [`save_state`](Self::save_state) does not cover.
    pub fn save_ext(&self) -> crate::savestate::Ssd1306Ext {
        crate::savestate::Ssd1306Ext {
            vram: self.vram.to_vec(),
            addr_mode: self.addr_mode,
            blanked: self.blanked,
        }
    }

    /// Restore [`save_ext`](Self::save_ext) state; call after `load_state`.
    pub fn load_ext(&mut self, s: &crate::savestate::Ssd1306Ext) {
        let len = s.vram.len().min(self.vram.len());
        self.vram[..len].copy_from_slice(&s.vram[..len]);
        self.addr_mode = s.addr_mode & 0x03;
        self.blanked = s.blanked;
    }

    /// Restore state from save state.
    pub fn load_state(&mut self, s: &crate::savestate::Ssd1306State) {
        let len = s.framebuffer.len().min(self.framebuffer.len());
        self.framebuffer[..len].copy_from_slice(&s.framebuffer[..len]);
        self.col_start = s.col_start.min(127);
        self.col_end = s.col_end.min(127);
        self.col = s.col.min(127);
        self.page_start = s.page_start.min(7);
        self.page_end = s.page_end.min(7);
        self.page = s.page.min(7);
        self.inverted = s.inverted;
        self.display_on = s.display_on;
        self.blanked = false;
        self.contrast = s.contrast;
        self.addr_mode = 0;
        // Reconstruct GDDRAM from restored RGBA framebuffer
        self.vram.fill(0);
        for page in 0..8 {
            for x in 0..SCREEN_WIDTH {
                let mut byte = 0u8;
                for bit in 0..8u8 {
                    let y = page * 8 + bit as usize;
                    let offset = (y * SCREEN_WIDTH + x) * 4;
                    let lit = self.framebuffer[offset] != 0;
                    if lit ^ self.inverted {
                        byte |= 1 << bit;
                    }
                }
                self.vram[page * SCREEN_WIDTH + x] = byte;
            }
        }
        self.cmd_state = CmdState::Ready;
        self.cmd_skip = 0;
        self.dirty = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_display_creation() {
        let display = Ssd1306::new();
        assert_eq!(display.col_start, 0);
        assert_eq!(display.col_end, 127);
        assert_eq!(display.page_end, 7);
    }

    #[test]
    fn test_set_column_address() {
        let mut display = Ssd1306::new();
        display.receive_command(0x21); // Set column address
        display.receive_command(10); // Start column
        display.receive_command(50); // End column
        assert_eq!(display.col_start, 10);
        assert_eq!(display.col_end, 50);
        assert_eq!(display.col, 10);
    }

    #[test]
    fn test_write_pixel_data() {
        let mut display = Ssd1306::new();
        // Set cursor to start
        display.receive_command(0x21);
        display.receive_command(0);
        display.receive_command(127);
        display.receive_command(0x22);
        display.receive_command(0);
        display.receive_command(7);

        // Write 0xFF to first column - all 8 pixels on
        display.receive_data(0xFF);
        assert!(display.dirty);

        // Check first 8 pixels in column 0
        for bit in 0..8 {
            let offset = (bit * SCREEN_WIDTH) * 4;
            assert_eq!(
                display.framebuffer[offset], display.contrast,
                "pixel ({}, {}) should be on",
                0, bit
            );
        }
    }
}
