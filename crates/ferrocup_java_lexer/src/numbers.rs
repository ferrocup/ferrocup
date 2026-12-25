//! The value of a number (JLS 3.10.1, 3.10.2).

use std::fmt;

use crate::TokenKind;
use crate::lexer::number_token;
use crate::units::{Cursor, UnitValue};

/// The value of an integer literal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntegerValue {
    /// An `int`. One in another radix than ten may be negative: `0xFFFFFFFF` is -1.
    Int(i32),
    /// A `long`, which is written with an `L` or an `l`. It may be negative as an `int` may.
    Long(i64),
}

/// The value of a floating-point literal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FloatingValue {
    /// A `float`, which is written with an `F` or an `f`.
    Float(f32),
    /// A `double`.
    Double(f64),
}

/// Why a literal has no value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumberError {
    /// The text is not one token of the kind asked for, or the lexer finds an error in it.
    NotANumber,
    /// The number is too large for its type.
    TooLarge,
    /// The number is not zero and rounds to zero in its type.
    TooSmall,
    /// The number is 2147483648, or 9223372036854775808 as a `long`, written in decimal. It is too
    /// large for its type unless a unary minus is before it, and is then the smallest value of the
    /// type.
    OnlyAfterMinus,
}

/// Says why, as part of a message to a person.
impl fmt::Display for NumberError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotANumber => "this is not a number",
            Self::TooLarge => "this number is too large for its type",
            Self::TooSmall => "this number is too small for its type, and would be zero",
            Self::OnlyAfterMinus => {
                "this number is too large for its type, unless a minus is before it"
            }
        })
    }
}

impl std::error::Error for NumberError {}

/// The value of an [`IntLiteral`](TokenKind::IntLiteral) or a
/// [`LongLiteral`](TokenKind::LongLiteral) from its text (JLS 3.10.1).
///
/// # Errors
///
/// Refuses a number that does not fit in its type, and a text that is no integer literal.
pub fn integer_value(written: &str) -> Result<IntegerValue, NumberError> {
    let is_long = match number_token(written) {
        Some(TokenKind::IntLiteral) => false,
        Some(TokenKind::LongLiteral) => true,
        _ => return Err(NumberError::NotANumber),
    };
    let text = characters(written);
    let digits = text.strip_suffix('l').unwrap_or(&text);
    let (digits, radix) = if let Some(digits) = digits.strip_prefix("0x") {
        (digits, 16)
    } else if let Some(digits) = digits.strip_prefix("0b") {
        (digits, 2)
    } else if digits.starts_with('0') {
        // A zero alone has the same value in decimal and in octal.
        (digits, 8)
    } else {
        (digits, 10)
    };
    // The text is one integer literal, so a value that is not read is one past every type.
    let value = u64::from_str_radix(digits, radix).map_err(|_| NumberError::TooLarge)?;
    if radix == 10 {
        // The least value of a type has no positive one of the same size.
        let least = if is_long {
            i64::MIN.unsigned_abs()
        } else {
            u64::from(i32::MIN.unsigned_abs())
        };
        if value == least {
            return Err(NumberError::OnlyAfterMinus);
        }
        if value > least {
            return Err(NumberError::TooLarge);
        }
    }
    if is_long {
        return Ok(IntegerValue::Long(value.cast_signed()));
    }
    let value = u32::try_from(value).map_err(|_| NumberError::TooLarge)?;
    Ok(IntegerValue::Int(value.cast_signed()))
}

/// The value of a [`FloatLiteral`](TokenKind::FloatLiteral) or a
/// [`DoubleLiteral`](TokenKind::DoubleLiteral) from its text (JLS 3.10.2): the value of its type that
/// is nearest, and of two that are as near, the even one.
///
/// # Errors
///
/// Refuses a number that rounds to infinity, one that is not zero and rounds to zero, and a text
/// that is no floating-point literal.
pub fn floating_value(written: &str) -> Result<FloatingValue, NumberError> {
    let is_float = match number_token(written) {
        Some(TokenKind::FloatLiteral) => true,
        Some(TokenKind::DoubleLiteral) => false,
        _ => return Err(NumberError::NotANumber),
    };
    let text = characters(written);
    if let Some(number) = text.strip_prefix("0x") {
        // The suffix comes after the exponent, where an `f` or a `d` is no digit.
        let (digits, exponent) = number.split_once('p').ok_or(NumberError::NotANumber)?;
        let exponent = exponent_value(exponent.trim_end_matches(['f', 'd']));
        return if is_float {
            let bits = hexadecimal(digits, exponent, &FLOAT)?;
            let bits = u32::try_from(bits).map_err(|_| NumberError::TooLarge)?;
            Ok(FloatingValue::Float(f32::from_bits(bits)))
        } else {
            let bits = hexadecimal(digits, exponent, &DOUBLE)?;
            Ok(FloatingValue::Double(f64::from_bits(bits)))
        };
    }
    let number = text.trim_end_matches(['f', 'd']);
    let (digits, exponent) = number.split_once('e').unwrap_or((number, "0"));
    let Some(decimal) = decimal(digits, exponent_value(exponent)) else {
        return Ok(if is_float {
            FloatingValue::Float(0.0)
        } else {
            FloatingValue::Double(0.0)
        });
    };
    // Rust reads a decimal number as the nearest value of the type, and of two the even one. A
    // `float` is read as one from the start, because rounding twice can give another value.
    let (is_infinite, is_zero, value) = if is_float {
        let value: f32 = decimal.parse().map_err(|_| NumberError::NotANumber)?;
        let is_zero = value.to_bits() == 0;
        (value.is_infinite(), is_zero, FloatingValue::Float(value))
    } else {
        let value: f64 = decimal.parse().map_err(|_| NumberError::NotANumber)?;
        let is_zero = value.to_bits() == 0;
        (value.is_infinite(), is_zero, FloatingValue::Double(value))
    };
    if is_infinite {
        Err(NumberError::TooLarge)
    } else if is_zero {
        Err(NumberError::TooSmall)
    } else {
        Ok(value)
    }
}

/// The characters of a number in lower case, without its underscores.
fn characters(written: &str) -> String {
    let mut text = String::with_capacity(written.len());
    let mut cursor = Cursor::new(written);
    while let Some(unit) = cursor.bump() {
        if let UnitValue::Character(character) = unit.value
            && character != '_'
        {
            text.push(character.to_ascii_lowercase());
        }
    }
    text
}

/// The largest exponent that is told from a larger one. The digits of a number that fits in a file
/// move its exponent by less than this, so past it a number is infinite, or zero, whatever they are.
const LARGEST_EXPONENT: i64 = 1 << 40;

/// The value of an exponent: digits, with a sign or without.
fn exponent_value(exponent: &str) -> i64 {
    let (is_negative, digits) = match exponent.strip_prefix('-') {
        Some(digits) => (true, digits),
        None => (false, exponent.trim_start_matches('+')),
    };
    // Only a number too large for an `i64` is not read.
    let size = digits.parse().unwrap_or(LARGEST_EXPONENT);
    let size = size.min(LARGEST_EXPONENT);
    if is_negative { -size } else { size }
}

/// A length or an index as an exponent. It is one into a text in memory, so it always fits.
fn as_exponent(length: usize) -> i64 {
    i64::try_from(length).unwrap_or(i64::MAX)
}

/// The number whose decimal digits, with or without a point, and whose exponent are given, written
/// as a fraction whose first digit is not zero. It is `None` when the number is zero.
///
/// Rust's reading of a number gives a wrong value when many zeros move the point, as in a one with a
/// million zeros after it and the exponent -1000000. Here none are left.
fn decimal(digits: &str, exponent: i64) -> Option<String> {
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    let all = [whole, fraction].concat();
    let significant = all.trim_start_matches('0');
    let leading_zeros = all.len() - significant.len();
    let significant = significant.trim_end_matches('0');
    if significant.is_empty() {
        return None;
    }
    let exponent = exponent + as_exponent(whole.len()) - as_exponent(leading_zeros);
    Some(format!("0.{significant}e{exponent}"))
}

/// A binary floating-point type.
struct Format {
    /// The bits of precision, with the one that is not stored.
    precision: u32,
    /// The exponent of the smallest normal number.
    smallest_exponent: i64,
    /// The exponent of the largest number.
    largest_exponent: i64,
}

const FLOAT: Format = Format {
    precision: f32::MANTISSA_DIGITS,
    smallest_exponent: -126,
    largest_exponent: 127,
};

const DOUBLE: Format = Format {
    precision: f64::MANTISSA_DIGITS,
    smallest_exponent: -1022,
    largest_exponent: 1023,
};

/// How many hexadecimal digits are kept. They have more bits than any type keeps, and of the rest it
/// only matters whether one is not zero.
const KEPT_DIGITS: usize = 30;

/// The bits of the number whose hexadecimal digits, with or without a point, and whose exponent of
/// two are given.
fn hexadecimal(digits: &str, exponent: i64, format: &Format) -> Result<u64, NumberError> {
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    let all = [whole, fraction].concat();
    let significant = all.trim_start_matches('0');
    let mut kept: u128 = 0;
    for digit in significant.chars().take(KEPT_DIGITS) {
        let digit = digit.to_digit(16).ok_or(NumberError::NotANumber)?;
        kept = kept << 4 | u128::from(digit);
    }
    if kept == 0 {
        return Ok(0);
    }
    let dropped = significant.get(KEPT_DIGITS..).unwrap_or_default();
    let has_more = dropped.contains(|digit| digit != '0');
    let digits_after_point = as_exponent(fraction.len()) - as_exponent(dropped.len());
    round(kept, has_more, exponent - 4 * digits_after_point, format)
}

/// The bits of `number` times two to the `scale`, and a little more with `has_more`, rounded to the
/// nearest value of `format`, and of two that are as near to the even one.
///
/// `number` is not zero, and with `has_more` it has more bits than the format keeps.
fn round(number: u128, has_more: bool, scale: i64, format: &Format) -> Result<u64, NumberError> {
    let stored_bits = format.precision - 1;
    let first_exponent = scale + i64::from(number.ilog2());
    // The exponent of the last bit that is kept. A number below the smallest normal one keeps fewer.
    let last_exponent = first_exponent.max(format.smallest_exponent) - i64::from(stored_bits);
    let dropped = last_exponent - scale;
    let mut rounded = if dropped >= i64::from(u128::BITS) {
        // Every bit is dropped, and they are less than half of the last bit that is kept.
        0
    } else if dropped > 0 {
        let kept = number >> dropped;
        let rest = number ^ (kept << dropped);
        let half = 1 << (dropped - 1);
        let is_up = rest > half || rest == half && (has_more || kept % 2 == 1);
        kept + u128::from(is_up)
    } else {
        // The number has no more bits than are kept.
        number << -dropped
    };
    if rounded == 0 {
        return Err(NumberError::TooSmall);
    }
    let mut exponent = first_exponent.max(format.smallest_exponent);
    if rounded >> format.precision == 1 {
        rounded >>= 1;
        exponent += 1;
    }
    if exponent > format.largest_exponent {
        return Err(NumberError::TooLarge);
    }
    // A normal number's first bit is not stored. Below the smallest one, the exponent stored is
    // zero, which is one less than the smallest exponent is stored as. So adding the first bit to
    // the exponent gives the right one for both.
    let exponent = u64::try_from(exponent - format.smallest_exponent).unwrap_or(0);
    let rounded = u64::try_from(rounded).unwrap_or(0);
    Ok((exponent << stored_bits) + rounded)
}

#[cfg(test)]
mod tests {
    use super::*;
    use NumberError::{NotANumber, OnlyAfterMinus, TooLarge, TooSmall};

    fn int(written: &str) -> Result<i32, NumberError> {
        match integer_value(written)? {
            IntegerValue::Int(value) => Ok(value),
            IntegerValue::Long(_) => panic!("{written} is a long"),
        }
    }

    fn long(written: &str) -> Result<i64, NumberError> {
        match integer_value(written)? {
            IntegerValue::Long(value) => Ok(value),
            IntegerValue::Int(_) => panic!("{written} is an int"),
        }
    }

    /// The bits of a `float`, so that two values are compared exactly.
    fn float(written: &str) -> Result<u32, NumberError> {
        match floating_value(written)? {
            FloatingValue::Float(value) => Ok(value.to_bits()),
            FloatingValue::Double(_) => panic!("{written} is a double"),
        }
    }

    /// The bits of a `double`.
    fn double(written: &str) -> Result<u64, NumberError> {
        match floating_value(written)? {
            FloatingValue::Double(value) => Ok(value.to_bits()),
            FloatingValue::Float(_) => panic!("{written} is a float"),
        }
    }

    #[test]
    fn an_integer_is_read_in_its_radix() {
        for (written, value) in [
            ("0", 0),
            ("00", 0),
            ("42", 42),
            ("1_000__000", 1_000_000),
            ("017", 15),
            ("0_17", 15),
            ("0x1F", 31),
            ("0Xcafe_BABE", -889_275_714),
            ("0b1010", 10),
            ("0B1_1", 3),
        ] {
            assert_eq!(int(written), Ok(value), "{written}");
        }
        assert_eq!(long("42L"), Ok(42));
        assert_eq!(long("0x1Fl"), Ok(31));
    }

    #[test]
    fn an_integer_goes_up_to_the_largest_of_its_type() {
        assert_eq!(int("2147483647"), Ok(i32::MAX));
        assert_eq!(int("2147483648"), Err(OnlyAfterMinus));
        assert_eq!(int("2147483649"), Err(TooLarge));
        assert_eq!(long("9223372036854775807L"), Ok(i64::MAX));
        assert_eq!(long("9223372036854775808L"), Err(OnlyAfterMinus));
        assert_eq!(long("9223372036854775809L"), Err(TooLarge));
        assert_eq!(long(&format!("1{}L", "0".repeat(100))), Err(TooLarge));
    }

    #[test]
    fn an_integer_in_another_radix_may_use_every_bit() {
        for all in [
            "0xFFFFFFFF",
            "037777777777",
            "0b11111111111111111111111111111111",
        ] {
            assert_eq!(int(all), Ok(-1), "{all}");
        }
        assert_eq!(int("0x80000000"), Ok(i32::MIN));
        assert_eq!(int("0x000000000000000000000000000000001"), Ok(1));
        for more in ["0x100000000", "040000000000"] {
            assert_eq!(int(more), Err(TooLarge), "{more}");
        }
        assert_eq!(long("0xFFFFFFFFFFFFFFFFL"), Ok(-1));
        assert_eq!(long("01777777777777777777777L"), Ok(-1));
        assert_eq!(long("0x10000000000000000L"), Err(TooLarge));
        assert_eq!(long("02000000000000000000000L"), Err(TooLarge));
    }

    #[test]
    fn a_decimal_number_is_rounded_to_the_nearest_value_of_its_type() {
        for (written, value) in [
            ("1.5", 1.5),
            ("1.", 1.0),
            (".5", 0.5),
            ("1e3", 1000.0),
            ("1D", 1.0),
            ("09.5", 9.5),
            ("1_0.2_5E-1_0d", 10.25e-10),
            ("0.0", 0.0),
            ("0e999999999999999999999", 0.0),
            ("1.7976931348623157e308", f64::MAX),
            ("2.2250738585072014e-308", f64::MIN_POSITIVE),
            ("4.9e-324", f64::from_bits(1)),
        ] {
            assert_eq!(double(written), Ok(value.to_bits()), "{written}");
        }
        assert_eq!(float("1.5f"), Ok(1.5_f32.to_bits()));
        assert_eq!(float("1F"), Ok(1.0_f32.to_bits()));
        assert_eq!(float("0f"), Ok(0));
        assert_eq!(float("3.4028235e38f"), Ok(f32::MAX.to_bits()));
        assert_eq!(float("1.4e-45f"), Ok(1));
        // As a `double` first, it would be halfway between two values, and round to the other one.
        assert_eq!(float("1.00000017881393432617187499f"), Ok(0x3F80_0001));
    }

    #[test]
    fn a_hexadecimal_number_is_rounded_to_the_nearest_value_of_its_type() {
        for (written, value) in [
            ("0x1.8p1", 3.0),
            ("0x.8p1", 1.0),
            ("0X1P+4D", 16.0),
            ("0x1.p-1_0", 0.000_976_562_5),
            ("0x0.0p99", 0.0),
            ("0x1.fffffffffffffp1023", f64::MAX),
            ("0x1p-1022", f64::MIN_POSITIVE),
            ("0x0.fffffffffffff8p-1022", f64::MIN_POSITIVE),
            ("0x1p-1074", f64::from_bits(1)),
            ("0x1.0000000000001p-1075", f64::from_bits(1)),
            // Halfway, it goes to the even one, unless a digit further on is not zero.
            ("0x1.00000000000008p0", 1.0),
            (
                "0x1.00000000000018p0",
                f64::from_bits(0x3FF0_0000_0000_0002),
            ),
            (
                "0x1.000000000000080000000000000000000000000001p0",
                f64::from_bits(0x3FF0_0000_0000_0001),
            ),
        ] {
            assert_eq!(double(written), Ok(value.to_bits()), "{written}");
        }
        assert_eq!(float("0x1.fffffep127f"), Ok(f32::MAX.to_bits()));
        assert_eq!(float("0x1p-149F"), Ok(1));
        assert_eq!(float("0x1.8p-149f"), Ok(2));
        assert_eq!(float("0x1.000001p0f"), Ok(1.0_f32.to_bits()));
    }

    #[test]
    fn a_number_that_rounds_to_infinity_or_to_zero_is_refused() {
        for written in ["1.8e308", "1e99999999999999999999", "0x1p1024"] {
            assert_eq!(double(written), Err(TooLarge), "{written}");
        }
        assert_eq!(double("0x1.fffffffffffff8p1023"), Err(TooLarge));
        for written in ["2.4e-324", "1e-99999999999999999999", "0x1p-1075"] {
            assert_eq!(double(written), Err(TooSmall), "{written}");
        }
        assert_eq!(double("0x1p-99999999999999999999"), Err(TooSmall));
        assert_eq!(float("3.5e38f"), Err(TooLarge));
        assert_eq!(float("0x1.ffffffp127f"), Err(TooLarge));
        assert_eq!(float("7e-46f"), Err(TooSmall));
        assert_eq!(float("0x1p-150f"), Err(TooSmall));
    }

    #[test]
    fn many_zeros_do_not_change_the_value() {
        let zeros = "0".repeat(1_000_000);
        let one = Ok(1.0_f64.to_bits());
        assert_eq!(double(&format!("1{zeros}e-1000000")), one);
        assert_eq!(double(&format!("0.{zeros}1e1000001")), one);
        assert_eq!(double(&format!("0x1{zeros}p-4000000")), one);
        assert_eq!(double(&format!("0x0.{zeros}1p4000004")), one);
    }

    #[test]
    fn a_number_written_with_escapes_has_the_same_value() {
        let escape = |character: char| format!("{}u{:04x}", '\\', u32::from(character));
        let written = format!("1{}{}", escape('_'), escape('2'));
        assert_eq!(int(&written), Ok(12));
        assert_eq!(double(&format!("1{}5", escape('.'))), Ok(1.5_f64.to_bits()));
    }

    #[test]
    fn every_float_is_read_back_from_its_hexadecimal_form() {
        for bits in (0..0x7F80_0000_u32).step_by(65_537) {
            // Below the smallest normal number, the first digit is a zero.
            let (first, exponent) = match bits >> 23 {
                0 => (0, -126),
                stored => (1, i64::from(stored) - 127),
            };
            let written = format!("0x{first}.{:06x}p{exponent}f", (bits & 0x7F_FFFF) << 1);
            assert_eq!(float(&written), Ok(bits), "{written}");
            let decimal = format!("{:e}f", f32::from_bits(bits));
            assert_eq!(float(&decimal), Ok(bits), "{decimal}");
        }
    }

    #[test]
    fn a_text_that_is_not_one_number_of_the_kind_is_refused() {
        let others = [
            "", "a", ".", "1 ", " 1", "1a", "1_", "08", "0x", "0b2", "1e", "0x1.0", "-1", "'1'",
            "1/**/", "1.5", "1f",
        ];
        for written in others {
            assert_eq!(integer_value(written), Err(NotANumber), "{written:?}");
        }
        for written in ["", ".", "1", "1L", "1e", "0x1.0", "1.5L", "1_.5", "1.5 "] {
            assert_eq!(floating_value(written), Err(NotANumber), "{written:?}");
        }
    }
}
