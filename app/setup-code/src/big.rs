//! A whole number of any size, with only what the share code needs of it.
use std::fmt;

/// 32 bits each, the lowest first, no zeros at the top.
#[derive(Debug, Clone, PartialEq)]
pub struct Big(Vec<u32>);

impl Big {
    pub fn zero() -> Big {
        Big(Vec::new())
    }

    pub fn one() -> Big {
        Big(vec![1])
    }

    pub fn is_zero(&self) -> bool {
        self.0.is_empty()
    }

    pub fn multiply_add(&mut self, by: u32, add: u32) {
        let mut carry = u64::from(add);
        for part in &mut self.0 {
            carry += u64::from(*part) * u64::from(by);
            *part = carry as u32;
            carry >>= 32;
        }
        if carry > 0 {
            self.0.push(carry as u32);
        }
    }

    /// Divides and says what is left over.
    pub fn divide(&mut self, by: u32) -> u32 {
        let mut rest = 0;
        for part in self.0.iter_mut().rev() {
            let n = rest << 32 | u64::from(*part);
            *part = (n / u64::from(by)) as u32;
            rest = n % u64::from(by);
        }
        while self.0.last() == Some(&0) {
            self.0.pop();
        }
        rest as u32
    }

    /// Puts bits behind the last one.
    pub fn push(&mut self, value: u32, bits: u32) {
        debug_assert!(value >> bits == 0, "{value} has more than {bits} bits");
        self.multiply_add(1 << bits, value);
    }

    /// How many bits it has.
    pub fn bits(&self) -> i64 {
        self.0
            .last()
            .map_or(0, |top| self.0.len() as i64 * 32 - i64::from(top.leading_zeros()))
    }

    /// Bit 0 is the lowest.
    pub fn bit(&self, at: i64) -> bool {
        self.0
            .get((at / 32) as usize)
            .is_some_and(|part| part >> (at % 32) & 1 == 1)
    }
}

/// Decimal.
impl fmt::Display for Big {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let (mut n, mut parts) = (self.clone(), Vec::new());
        while !n.is_zero() {
            parts.push(n.divide(1_000_000_000));
        }
        write!(f, "{}", parts.pop().unwrap_or(0))?;
        parts.iter().rev().try_for_each(|part| write!(f, "{part:09}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decimal_keeps_the_zeros_in_the_middle() {
        let mut n = Big::one();
        for _ in 0..40 {
            n.multiply_add(10, 0);
        }
        n.multiply_add(1, 7);
        assert_eq!(n.to_string(), format!("1{}7", "0".repeat(39)));
        assert_eq!(Big::zero().to_string(), "0");
    }

    #[test]
    fn dividing_undoes_multiplying() {
        let mut n = Big::one();
        let digits: Vec<u32> = (0..500).map(|i| i * 31 % 58).collect();
        for &d in &digits {
            n.multiply_add(58, d);
        }
        for &d in digits.iter().rev() {
            assert_eq!(n.divide(58), d);
        }
        assert_eq!(n, Big::one());
    }

    #[test]
    fn bits_are_where_they_were_put() {
        let mut n = Big::one();
        n.push(0b1011, 4);
        n.push(0, 40 - 9);
        assert_eq!(n.bits(), 36);
        let set: Vec<_> = (0..40).filter(|&i| n.bit(i)).collect();
        assert_eq!(set, [31, 32, 34, 35]);
    }
}
