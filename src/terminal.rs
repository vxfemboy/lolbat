use nu_ansi_term::Color::{self, Fixed, Rgb};
use nu_ansi_term::{self, Style};

use syntect::highlighting::{self, FontStyle};

pub fn to_ansi_color(color: highlighting::Color, true_color: bool) -> Option<nu_ansi_term::Color> {
    if color.a == 0 {
        // Themes can specify one of the user-configurable terminal colors by
        // encoding them as #RRGGBBAA with AA set to 00 (transparent) and RR set
        // to the 8-bit color palette number. The built-in themes ansi, base16,
        // and base16-256 use this.
        Some(match color.r {
            // For the first 8 colors, use the Color enum to produce ANSI escape
            // sequences using codes 30-37 (foreground) and 40-47 (background).
            // For example, red foreground is \x1b[31m. This works on terminals
            // without 256-color support.
            0x00 => Color::Black,
            0x01 => Color::Red,
            0x02 => Color::Green,
            0x03 => Color::Yellow,
            0x04 => Color::Blue,
            0x05 => Color::Purple,
            0x06 => Color::Cyan,
            0x07 => Color::White,
            // For all other colors, use Fixed to produce escape sequences using
            // codes 38;5 (foreground) and 48;5 (background). For example,
            // bright red foreground is \x1b[38;5;9m. This only works on
            // terminals with 256-color support.
            //
            // TODO: When ansi_term adds support for bright variants using codes
            // 90-97 (foreground) and 100-107 (background), we should use those
            // for values 0x08 to 0x0f and only use Fixed for 0x10 to 0xff.
            n => Fixed(n),
        })
    } else if color.a == 1 {
        // Themes can specify the terminal's default foreground/background color
        // (i.e. no escape sequence) using the encoding #RRGGBBAA with AA set to
        // 01. The built-in theme ansi uses this.
        None
    } else if true_color {
        Some(Rgb(color.r, color.g, color.b))
    } else {
        Some(Fixed(ansi_colours::ansi256_from_rgb((
            color.r, color.g, color.b,
        ))))
    }
}

const PALETTE: [u8; 30] = [
    39, 38, 44, 43, 49, 48, 84, 83, 119, 118, 154, 148, 184, 178, 214, 208, 209, 203, 204, 198,
    199, 163, 164, 128, 129, 93, 99, 63, 69, 33,
];

fn push_channel(output: &mut String, value: u8) {
    if value >= 100 {
        output.push(char::from(b'0' + value / 100));
    }
    if value >= 10 {
        output.push(char::from(b'0' + value / 10 % 10));
    }
    output.push(char::from(b'0' + value % 10));
}

fn push_rgb(output: &mut String, r: u8, g: u8, b: u8) {
    output.push_str("\x1b[38;2;");
    push_channel(output, r);
    output.push(';');
    push_channel(output, g);
    output.push(';');
    push_channel(output, b);
    output.push('m');
}

fn push_rainbow_rgb(output: &mut String, theta: f64) {
    let offset = 0.1;
    let r = ((offset + (1.0 - offset) * (0.5 + 0.5 * (theta + 0.0).sin())) * 255.0) as u8;
    let g = ((offset
        + (1.0 - offset) * (0.5 + 0.5 * (theta + 2.0 * std::f64::consts::PI / 3.0).sin()))
        * 255.0) as u8;
    let b = ((offset
        + (1.0 - offset) * (0.5 + 0.5 * (theta + 4.0 * std::f64::consts::PI / 3.0).sin()))
        * 255.0) as u8;
    push_rgb(output, r, g, b);
}

/// Paints each Unicode scalar using a single animation phase for this span.
pub fn rainbow_text(
    text: &str,
    start_position: usize,
    line_number: usize,
    true_color: bool,
) -> String {
    if text.is_empty() {
        return String::new();
    }
    let offx = (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        % 300) as f64
        / 300.0;
    rainbow_text_at(text, start_position, line_number, true_color, offx)
}

fn rainbow_text_at(
    text: &str,
    start_position: usize,
    line_number: usize,
    true_color: bool,
    offx: f64,
) -> String {
    use std::sync::OnceLock;

    static PREFIXES: OnceLock<[String; PALETTE.len()]> = OnceLock::new();
    let prefixes = (!true_color)
        .then(|| PREFIXES.get_or_init(|| PALETTE.map(|code| Fixed(code).prefix().to_string())));
    // Longest foreground escape plus reset, excluding the scalar itself.
    let overhead = if true_color { 23 } else { 15 };
    let mut result = String::with_capacity(text.len() + text.chars().count() * overhead);
    let vertical = line_number as f64 * 0.1;
    for (i, c) in text.chars().enumerate() {
        let horizontal = (start_position + i) as f64 * 0.23;
        if let Some(prefixes) = prefixes {
            let index = (offx * PALETTE.len() as f64 + horizontal + vertical) as usize;
            result.push_str(&prefixes[index % PALETTE.len()]);
        } else {
            let theta = horizontal / 5.0 + vertical + offx * std::f64::consts::PI;
            push_rainbow_rgb(&mut result, theta);
        }
        result.push(c);
        result.push_str(nu_ansi_term::ansi::RESET);
    }
    result
}

pub fn as_terminal_escaped(
    style: highlighting::Style,
    text: &str,
    true_color: bool,
    colored: bool,
    italics: bool,
    background_color: Option<highlighting::Color>,
) -> String {
    if text.is_empty() {
        return text.to_string();
    }

    let mut style = if !colored {
        Style::default()
    } else {
        let mut color = Style {
            foreground: to_ansi_color(style.foreground, true_color),
            ..Style::default()
        };
        if style.font_style.contains(FontStyle::BOLD) {
            color = color.bold();
        }
        if style.font_style.contains(FontStyle::UNDERLINE) {
            color = color.underline();
        }
        if italics && style.font_style.contains(FontStyle::ITALIC) {
            color = color.italic();
        }
        color
    };

    style.background = background_color.and_then(|c| to_ansi_color(c, true_color));
    style.paint(text).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgb_prefixes_match_ansi_term() {
        for value in 0..=u8::MAX {
            let mut prefix = String::new();
            push_rgb(&mut prefix, value, 255 - value, value);
            assert_eq!(prefix, Rgb(value, 255 - value, value).prefix().to_string());
        }
        assert_eq!(
            rainbow_text_at("界", 0, 0, true, 0.0),
            Rgb(140, 239, 40).paint("界").to_string()
        );
    }

    #[test]
    fn palette_tracks_scalars_and_wraps_at_a_fixed_phase() {
        let text = "xß界🦀e\u{301}\x1b\t".repeat(20);
        let mut expected = String::new();
        for (i, c) in text.chars().enumerate() {
            let index = (0.5 * 30.0 + (17 + i) as f64 * 0.23 + 7.0 * 0.1) as usize;
            let color = Fixed(PALETTE[index % PALETTE.len()]);
            expected.push_str(&color.paint(c.to_string()).to_string());
        }
        assert_eq!(rainbow_text_at(&text, 17, 7, false, 0.5), expected);
        assert!(rainbow_text("", 17, 7, false).is_empty());
    }
}
