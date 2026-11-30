// SPDX-License-Identifier: MPL-2.0
use vstd::prelude::*;

use int_to_c_enum::TryFromInt;

// State the expected conversion independently of the derive expansion.
macro_rules! conversion_spec {
    ($ty:ident, $repr:ty, $input:ident, $error:expr, $($number:literal => $variant:ident),+) => {
        #[cfg(verus_keep_ghost)]
        verus! {
            impl vstd::std_specs::convert::TryFromSpecImpl<$repr> for $ty {
                open spec fn obeys_try_from_spec() -> bool { true }

                closed spec fn try_from_spec($input: $repr) -> Result<Self, Self::Error> {
                    $(if $input == $number { Ok(Self::$variant) } else)* { Err($error) }
                }
            }
        }
    };
}

#[verus_verify]
#[repr(u8)]
#[derive(Debug, Eq, PartialEq, TryFromInt)]
enum Color {
    Red = 1,
    Blue = 2,
    Green = 3,
}

conversion_spec!(Color, u8, n, int_to_c_enum::TryFromIntError, 1 => Red, 2 => Blue, 3 => Green);

#[test]
fn conversion() {
    let color = Color::try_from(1).unwrap();
    println!("color = {color:?}");
    assert!(color == Color::Red);
}

#[test]
fn invalid_value() {
    let color = Color::try_from(4);
    assert!(matches!(color, Err(int_to_c_enum::TryFromIntError)));
}

/* #[test] */
fn implicit_discriminants() {
    #[repr(u8)]
    #[verus_verify]
    #[derive(Debug, Eq, PartialEq, TryFromInt)]
    enum Color {
        Red,
        Yellow,
        Blue,
    }

    conversion_spec!(Color, u8, n, int_to_c_enum::TryFromIntError, 0 => Red, 1 => Yellow, 2 => Blue);

    assert_eq!(Color::try_from(0).unwrap(), Color::Red);
    assert_eq!(Color::try_from(1).unwrap(), Color::Yellow);
    assert_eq!(Color::try_from(2).unwrap(), Color::Blue);
    assert!(Color::try_from(3).is_err());
}

/* #[test] */
fn mixed_discriminants() {
    #[repr(i8)]
    #[verus_verify]
    #[derive(Debug, Eq, PartialEq, TryFromInt)]
    enum Value {
        Zero,
        One,
        Ten = 10,
        Eleven,
        NegativeThree = -3,
        NegativeTwo,
    }

    conversion_spec!(Value, i8, n, int_to_c_enum::TryFromIntError, 0 => Zero, 1 => One, 10 => Ten, 11 => Eleven, -3 => NegativeThree, -2 => NegativeTwo);

    assert_eq!(Value::try_from(0).unwrap(), Value::Zero);
    assert_eq!(Value::try_from(1).unwrap(), Value::One);
    assert_eq!(Value::try_from(10).unwrap(), Value::Ten);
    assert_eq!(Value::try_from(11).unwrap(), Value::Eleven);
    assert_eq!(Value::try_from(-3).unwrap(), Value::NegativeThree);
    assert_eq!(Value::try_from(-2).unwrap(), Value::NegativeTwo);
    assert!(Value::try_from(2).is_err());
    assert!(Value::try_from(-1).is_err());
}

/* #[test] */
fn constant_expression_discriminants() {
    #[repr(u8)]
    #[verus_verify]
    #[derive(Debug, Eq, PartialEq, TryFromInt)]
    enum Value {
        Eight = 1 << 3,
        Nine,
        Eleven = Self::Nine as u8 + 2,
        Twelve,
        AlmostMax = u8::MAX - 1,
        Max,
    }

    conversion_spec!(Value, u8, n, int_to_c_enum::TryFromIntError, 8 => Eight, 9 => Nine, 11 => Eleven, 12 => Twelve, 254 => AlmostMax, 255 => Max);

    assert_eq!(Value::try_from(8).unwrap(), Value::Eight);
    assert_eq!(Value::try_from(9).unwrap(), Value::Nine);
    assert_eq!(Value::try_from(11).unwrap(), Value::Eleven);
    assert_eq!(Value::try_from(12).unwrap(), Value::Twelve);
    assert_eq!(Value::try_from(254).unwrap(), Value::AlmostMax);
    assert_eq!(Value::try_from(255).unwrap(), Value::Max);
    assert!(Value::try_from(10).is_err());
}

/* #[test] */
fn custom_error_constructor() {
    #[verus_verify]
    #[derive(Debug, Eq, PartialEq)]
    enum ConversionError {
        InvalidInteger(u16),
    }

    #[repr(u16)]
    #[verus_verify]
    #[derive(Debug, Eq, PartialEq, TryFromInt)]
    #[try_from_int(
        error_type = ConversionError,
        error_fn = ConversionError::InvalidInteger,
    )]
    enum Value {
        Valid = 1,
    }

    conversion_spec!(Value, u16, n, ConversionError::InvalidInteger(n), 1 => Valid);

    assert_eq!(Value::try_from(1), Ok(Value::Valid));
    assert_eq!(
        Value::try_from(256),
        Err(ConversionError::InvalidInteger(256))
    );
}

/* #[test] */
fn custom_error_closure() {
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[verus_verify]
    static CALLS: AtomicUsize = AtomicUsize::new(0);

    #[verus_verify]
    #[derive(Debug, Eq, PartialEq)]
    struct ConversionError<T> {
        value: T,
        context: &'static str,
    }

    #[repr(i8)]
    #[verus_verify]
    #[derive(Debug, Eq, PartialEq, TryFromInt)]
    #[try_from_int(
        error_type = ConversionError<i8>,
        error_fn = verus_exec_expr!(|value: i8| -> (r: ConversionError<i8>)
            ensures r == (ConversionError { value, context: "invalid value" })
        {
            CALLS.fetch_add(1, Ordering::Relaxed);
            ConversionError { value, context: "invalid value" }
        }),
    )]
    enum Value {
        Valid,
    }

    conversion_spec!(Value, i8, n, ConversionError { value: n, context: "invalid value" }, 0 => Valid);

    assert_eq!(Value::try_from(0), Ok(Value::Valid));
    assert_eq!(CALLS.load(Ordering::Relaxed), 0);
    assert_eq!(
        Value::try_from(-1),
        Err(ConversionError {
            value: -1,
            context: "invalid value",
        })
    );
    assert_eq!(CALLS.load(Ordering::Relaxed), 1);
}

/* #[test] */
fn custom_fixed_error() {
    #[verus_verify]
    #[derive(Debug, Eq, PartialEq)]
    struct InvalidValue;

    #[repr(u8)]
    #[verus_verify]
    #[derive(Debug, Eq, PartialEq, TryFromInt)]
    #[try_from_int(error_type = InvalidValue, error_value = InvalidValue)]
    enum Value {
        Valid,
    }

    conversion_spec!(Value, u8, n, InvalidValue, 0 => Valid);

    assert_eq!(Value::try_from(0), Ok(Value::Valid));
    assert_eq!(Value::try_from(1), Err(InvalidValue));
    assert_eq!(Value::try_from(2), Err(InvalidValue));
}

/* #[test] */
fn custom_error_factory() {
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[verus_verify]
    static CALLS: AtomicUsize = AtomicUsize::new(0);

    #[verus_spec(f => ensures
        forall|n: u32| f.requires((n,)),
        forall|n: u32, r: u32| f.ensures((n,), r) ==> r == n,
    )]
    fn value() -> impl FnOnce(u32) -> u32 {
        CALLS.fetch_add(1, Ordering::Relaxed);
        verus_exec_expr!(|input: u32| -> (r: u32) ensures r == input { input })
    }

    #[repr(u32)]
    #[verus_verify]
    #[derive(Debug, Eq, PartialEq, TryFromInt)]
    #[try_from_int(error_type = u32, error_fn = value())]
    enum Value {
        Valid,
    }

    conversion_spec!(Value, u32, n, n, 0 => Valid);

    assert_eq!(Value::try_from(0), Ok(Value::Valid));
    assert_eq!(CALLS.load(Ordering::Relaxed), 0);
    assert_eq!(Value::try_from(1), Err(1));
    assert_eq!(CALLS.load(Ordering::Relaxed), 1);
}

/* #[test] */
fn custom_error_value_expression() {
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[verus_verify]
    static CALLS: AtomicUsize = AtomicUsize::new(0);

    use vstd::std_specs::convert::FromSpec;

    #[verus_spec(r => ensures
        <String as FromSpec<&str>>::obeys_from_spec() ==>
            r == <String as FromSpec<&str>>::from_spec("invalid value"),
    )]
    fn value() -> String {
        CALLS.fetch_add(1, Ordering::Relaxed);
        String::from("invalid value")
    }

    #[repr(u8)]
    #[verus_verify]
    #[derive(Debug, Eq, PartialEq, TryFromInt)]
    #[try_from_int(error_type = String, error_value = value())]
    enum Value {
        Valid,
    }

    verus! {

impl vstd::std_specs::convert::TryFromSpecImpl<u8> for Value {
    open spec fn obeys_try_from_spec() -> bool {
        <String as FromSpec<&str>>::obeys_from_spec()
    }

    closed spec fn try_from_spec(n: u8) -> Result<Self, String> {
        if n == 0 {
            Ok(Self::Valid)
        } else {
            Err(<String as FromSpec<&str>>::from_spec("invalid value"))
        }
    }
}

} // verus!
    assert_eq!(Value::try_from(0), Ok(Value::Valid));
    assert_eq!(CALLS.load(Ordering::Relaxed), 0);
    assert_eq!(Value::try_from(1), Err(String::from("invalid value")));
    assert_eq!(CALLS.load(Ordering::Relaxed), 1);
    assert_eq!(Value::try_from(2), Err(String::from("invalid value")));
    assert_eq!(CALLS.load(Ordering::Relaxed), 2);
}
