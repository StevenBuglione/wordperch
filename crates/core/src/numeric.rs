#![expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    clippy::cast_possible_wrap,
    reason = "the one place a lossy numeric conversion is written, each named for what it loses"
)]

pub trait Approx<T>: Copy {
    fn approx(self) -> T;
}

pub trait Saturate<T>: Copy {
    fn saturate(self) -> T;
}

pub trait Wrap<T>: Copy {
    fn wrap(self) -> T;
}

macro_rules! approx {
    ($to:ty => $($from:ty),*) => {$(
        impl Approx<$to> for $from {
            #[inline]
            fn approx(self) -> $to {
                self as $to
            }
        }
    )*};
}

macro_rules! saturate {
    ($from:ty => $($to:ty),*) => {$(
        impl Saturate<$to> for $from {
            #[inline]
            fn saturate(self) -> $to {
                self as $to
            }
        }
    )*};
}

macro_rules! wrap {
    ($from:ty => $($to:ty),*) => {$(
        impl Wrap<$to> for $from {
            #[inline]
            fn wrap(self) -> $to {
                self as $to
            }
        }
    )*};
}

approx!(f64 => u64, u128, usize, i64, i128, isize);
approx!(f32 => u32, u64, u128, usize, i32, i64, i128, isize);
saturate!(f64 => u8, u16, u32, u64, usize, i8, i16, i32, i64, isize, f32);
saturate!(f32 => u8, u16, u32, u64, usize, i8, i16, i32, i64, isize);
wrap!(u16 => u8, i8, i16);
wrap!(u32 => u8, u16, i8, i16, i32, usize);
wrap!(u64 => u8, u16, u32, i8, i16, i32, i64, usize, isize);
wrap!(u128 => u8, u16, u32, u64, i64);
wrap!(usize => u8, u16, u32, u64, i8, i16, i32, i64, isize);
wrap!(i8 => u8);
wrap!(i16 => u8, i8, u16);
wrap!(i32 => u8, u16, i8, i16, u32, usize);
wrap!(i64 => u8, u16, u32, u64, i8, i16, i32, usize, isize);
wrap!(i128 => u64, i64);
wrap!(isize => u8, u32, i32, usize, u64);

#[cfg(test)]
mod tests {
    use super::{Approx, Saturate, Wrap};

    #[test]
    fn each_conversion_keeps_the_behaviour_of_as() {
        assert!((Approx::<f64>::approx(u64::MAX) - 18_446_744_073_709_551_615_f64).abs() < 1.0);
        assert!((Approx::<f32>::approx(3_usize) - 3.0).abs() < f32::EPSILON);
        assert_eq!(Saturate::<i64>::saturate(f64::NAN), 0);
        assert_eq!(Saturate::<u8>::saturate(300.7_f64), 255);
        assert_eq!(Saturate::<i32>::saturate(-2.9_f64), -2);
        assert_eq!(Saturate::<u32>::saturate(-1.0_f32), 0);
        assert_eq!(Wrap::<u8>::wrap(0x1234_u32), 0x34);
        assert_eq!(Wrap::<i32>::wrap(u32::MAX), -1);
        assert_eq!(Wrap::<u64>::wrap(-1_i64), u64::MAX);
    }
}
