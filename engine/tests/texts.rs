//! Format Into String, Match Pattern and Search 1D Array.
use vicraft_engine::{texts::{find, format}, value::Value};

#[test]
fn values_go_into_a_text() {
    let n = |v| Value::Num(v);
    for (f, v, w) in [
        ("%d", n(3.6), "4"), ("%05d", n(-42.0), "-0042"), ("%5d|", n(42.0), "   42|"), ("%-5d|", n(42.0), "42   |"), ("%+d", n(7.0), "+7"),
        ("%.2f V", n(3.14159), "3.14 V"), ("%f", n(1.5), "1.500000"), ("%8.3f", n(-2.5), "  -2.500"), ("%.3e", n(12345.678), "1.235E+04"), ("%.1e", n(0.00012), "1.2E-04"),
        ("%g", n(0.0001), "0.0001"), ("%g", n(1e10), "1E+10"), ("%g", n(2.5), "2.5"), ("%g", n(0.0), "0"), ("%x", n(255.0), "FF"), ("%x", n(-1.0), "FFFFFFFF"), ("%o", n(8.0), "10"), ("%b", n(5.0), "101"),
        ("%s", Value::text("abc"), "abc"), ("%.2s", Value::text("abc"), "ab"), ("%6s", Value::text("abc"), "   abc"), ("%s", Value::Bool(true), "TRUE"), ("%d", Value::Bool(true), "1"),
        ("100%% of %d\\n", n(5.0), "100% of 5\n"), ("%f", n(f64::NAN), "NaN"), ("%5.1f", n(f64::INFINITY), "  Inf"), ("%.1p", n(4700.0), "4.7k"),
        ("%", n(1.0), "%"), ("%q", n(1.0), "%q"), ("%99999999999999999999d", n(1.0), "1"),
    ] {
        assert_eq!(format(f, &[&v]), w, "{f}");
    }
    assert_eq!(format("%d of %d", &[&n(1.0)]), "1 of ");
    assert_eq!(format("%s = %.1f °C", &[&Value::text("T"), &n(20.0)]), "T = 20.0 °C");
}

#[test]
fn patterns_find_their_text() {
    let m = |t: &str, p: &str, from, plain| {
        let c: Vec<char> = t.chars().collect();
        find(&c, p, from, plain).map(|(a, b)| (a, c[a..b].iter().collect::<String>()))
    };
    for (t, p, at, w) in [
        ("Temp: 21.5 C", "[0-9]+", 6, "21"), ("Temp: 21.5 C", "[0-9.]+", 6, "21.5"), ("aXbX", "X", 1, "X"), ("abc", "b*c", 1, "bc"), ("ac", "b?c", 1, "c"), ("a.b", "\\.", 1, "."),
        ("  x", "[~ ]", 2, "x"), ("  x", "[^ ]+", 2, "x"), ("line\r\n", "\\r\\n", 4, "\r\n"), ("tab\there", "\\09", 3, "\t"), ("abcabc", "^abc", 0, "abc"), ("abcabc", "abc$", 3, "abc"),
        ("file.txt", "\\.[a-z]+$", 4, ".txt"), ("aaa", "a*a", 0, "aaa"), ("°C=5", "=", 2, "="), ("a+b", "+", 1, "+"), ("x[1", "[", 1, "["),
    ] {
        assert_eq!(m(t, p, 0, false), Some((at, w.to_string())), "{p} in {t}");
    }
    assert_eq!(m("abc", "x", 0, false), None);
    assert_eq!(m("abab", "ab", 1, false), Some((2, "ab".into())));
    assert_eq!(m("a.b.c", ".", 0, true), Some((1, ".".into())));
    assert_eq!(m("abc", "a", 9, false), None);
    // A pattern that would take a careless matcher for ever.
    assert_eq!(m(&"a".repeat(3000), "a*a*a*a*a*b", 0, false), None);
}
