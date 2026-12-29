//! `embedded_charts::config`, called at run time.

use embedded_charts::config;

#[test]
fn the_config_functions_follow_the_features() {
    // Function pointers: a direct call of a `const fn` may be folded away.
    let checks: [(fn() -> bool, bool); 5] = [
        (config::has_std, cfg!(feature = "std")),
        (config::has_floating_point, cfg!(feature = "floating-point")),
        (
            config::has_fixed_point,
            cfg!(feature = "fixed-point")
                && !cfg!(any(feature = "floating-point", feature = "libm-math")),
        ),
        (
            config::has_integer_math,
            cfg!(feature = "integer-math")
                && !cfg!(any(
                    feature = "floating-point",
                    feature = "libm-math",
                    feature = "fixed-point",
                    feature = "cordic-math"
                )),
        ),
        (config::has_animations, cfg!(feature = "animations")),
    ];
    for (index, (check, expected)) in checks.into_iter().enumerate() {
        assert_eq!(check(), expected, "check {index}");
    }
}
