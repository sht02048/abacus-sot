use crate::amount::{Amount, PARSE_NO_MIGRATE, PRINT_ELIDE_COMMODITY_QUOTES};
use crate::amount_parse::{commodity_format_directive, conversion_directive, default_commodity_directive};
use crate::annotate::KeepDetails;
use crate::balance::Balance;
use crate::commodity::{self, STYLE_TIME_COLON};
use crate::datetime::{set_epoch, Date, DateTime};
use crate::pool;

fn amt(s: &str) -> Amount {
    Amount::parse_str(s, 0).unwrap()
}

fn day(y: i32, m: u32, d: u32) -> DateTime {
    DateTime::from_date(Date::from_ymd(y, m, d).unwrap())
}

fn fresh() {
    pool::reset();
    commodity::set_time_colon_by_default(false);
    set_epoch(Some(day(2025, 6, 1)));
}

fn price(line: &str) {
    pool::parse_price_directive(line, false, false).unwrap().unwrap();
}

fn eval_shown(a: &Amount) -> String {
    if a.is_zero() {
        "0".to_string()
    } else {
        a.to_string()
    }
}

#[test]
fn rounding_ties_fixture() {
    fresh();
    let dollar = amt("$1.00");
    let cases = [
        ("0.005", "0"),
        ("0.015", "$0.01"),
        ("0.025", "$0.02"),
        ("0.035", "$0.03"),
        ("0.045", "$0.05"),
        ("0.055", "$0.06"),
        ("0.065", "$0.07"),
        ("0.075", "$0.08"),
        ("0.085", "$0.08"),
        ("0.095", "$0.10"),
        ("0.105", "$0.11"),
        ("0.115", "$0.12"),
        ("0.125", "$0.12"),
        ("0.135", "$0.13"),
        ("0.145", "$0.14"),
        ("0.155", "$0.15"),
        ("0.165", "$0.17"),
        ("0.175", "$0.17"),
        ("0.185", "$0.19"),
        ("0.195", "$0.19"),
        ("0.205", "$0.20"),
        ("0.215", "$0.21"),
        ("0.225", "$0.23"),
        ("0.235", "$0.24"),
        ("0.245", "$0.25"),
        ("0.255", "$0.25"),
        ("0.265", "$0.26"),
        ("0.275", "$0.27"),
        ("0.285", "$0.28"),
        ("0.295", "$0.29"),
        ("0.305", "$0.30"),
        ("0.375", "$0.38"),
        ("1.005", "$1.00"),
        ("1.115", "$1.12"),
        ("1.125", "$1.12"),
        ("2.675", "$2.67"),
        ("0.0625", "$0.06"),
        ("0.1875", "$0.19"),
    ];
    for (x, want) in cases {
        let got = dollar.times(&amt(x));
        assert_eq!(eval_shown(&got), want, "$1.00 * {}", x);
    }
}

#[test]
fn rounding_modes_fixture() {
    fresh();
    let v = amt("$1.00").times(&amt("0.125"));
    assert_eq!(v.roundto(2).to_string(), "$0.13");
    assert_eq!(v.to_string(), "$0.12");
    assert_eq!(v.unrounded().to_string(), "$0.125");
    assert_eq!(v.display_rounded().to_string(), "$0.13");
    assert_eq!(amt("$1.00").times(&amt("-1.239")).truncated().unrounded().to_string(), "$-1.23");
}

#[test]
fn division_and_percent_fixtures() {
    fresh();
    assert_eq!(amt("1").divided_by(&amt("3")).unwrap().to_string(), "0.333333");
    assert_eq!(amt("10").divided_by(&amt("4")).unwrap().to_string(), "2.5");
    assert_eq!(amt("$1.00").divided_by(&amt("3")).unwrap().to_string(), "$0.33");
    assert_eq!(amt("$1").divided_by(&amt("0")).unwrap_err().msg, "Divide by zero");

    fresh();
    let a = amt("$1000");
    let pct = amt("19%");
    assert_eq!(a.times(&pct).to_string(), "$190");
    assert_eq!(amt("$1190").divided_by(&pct).unwrap().to_string(), "$6263");

    fresh();
    let third = amt("$1").divided_by(&amt("3")).unwrap();
    assert!(third.is_zero());
    assert!(!third.is_realzero());
}

#[test]
fn big_amounts_fixture() {
    fresh();
    let big = amt("123456789012345678901234567890.12 BIG");
    let tiny = amt("0.12345678901234567890 TINY");
    assert_eq!(big.to_string(), "123456789012345678901234567890.12 BIG");
    assert_eq!(big.negated().to_string(), "-123456789012345678901234567890.12 BIG");
    assert_eq!(tiny.negated().to_string(), "-0.12345678901234567890 TINY");
}

#[test]
fn output_shape() {
    fresh();
    assert_eq!(amt("-$2").to_string(), "$-2");
    assert_eq!(amt("$-5.5").to_string(), "$-5.5");
    let q = amt("\"MY FUND 2\" 3");
    assert_eq!(q.to_string(), "\"MY FUND 2\" 3");
    assert_eq!(q.print(PRINT_ELIDE_COMMODITY_QUOTES), "MY FUND 2 3");
    let abc = amt("10 \"ABC\"");
    assert_eq!(abc.to_string(), "10 ABC");
}

#[test]
fn style_flags_accumulate() {
    fresh();
    amt("$1");
    amt("1000 EUR");
    amt("EUR 2,500.5");
    let y = amt("$1,234.567");
    amt("10.5 CHF");
    let z = amt("CHF 1'000'000");
    assert_eq!(y.to_string(), "$1,234.567");
    assert_eq!(amt("3500.5 EUR").to_string(), "3,500.5 EUR");
    assert_eq!(z.plus(&amt("10.5 CHF")).unwrap().to_string(), "1'000'010.5 CHF");
}

#[test]
fn format_and_decimal_places() {
    fresh();
    let dollar = pool::find_or_create("$");
    commodity_format_directive(&dollar, "$1,000.000").unwrap();
    let eur = pool::find_or_create("EUR");
    commodity_format_directive(&eur, "1.000,00 EUR").unwrap();
    let x = amt("$1.5");
    assert_eq!(x.to_string(), "$1.500");
    assert_eq!(Amount::parse_str("1234.5 EUR", 0).unwrap_err().msg, "Incorrect use of thousand-mark period");
    let e = amt("1234,5 EUR");
    assert_eq!(e.to_string(), "1.234,50 EUR");
    assert_eq!(amt("$1.12345").to_string(), "$1.123");
    assert_eq!(
        commodity_format_directive(&dollar, "1,00 EUR").unwrap_err().msg,
        "commodity directive symbol $ and format directive symbol EUR should be the same"
    );
}

#[test]
fn default_commodity_directive_fixture() {
    fresh();
    default_commodity_directive("1.000,00 EUR").unwrap();
    assert_eq!(amt("1234").to_string(), "1234");
    assert_eq!(amt("5,5 EUR").to_string(), "5,50 EUR");
    assert_eq!(pool::default_commodity().unwrap().symbol(), "EUR");
}

#[test]
fn precision_from_price_fixture() {
    fresh();
    price("2024-01-01 AAPL $100");
    price("2024-02-01 AAPL $110.5");
    price("2024-03-01 AAPL $120");
    price("2024-03-01 AAPL $125");
    price("2024-01-01 EUR $1.10");
    price("2024-01-01 GBP 1.2 EUR");
    let dollar = pool::find("$").unwrap();
    assert_eq!(dollar.precision(), 1);
    assert_eq!(pool::find("EUR").unwrap().precision(), 0);
    amt("100 EUR");
    assert_eq!(amt("$-1610").to_string(), "$-1610.0");
    amt("$7");
    assert_eq!(dollar.precision(), 1);
    amt("$7.25");
    assert_eq!(dollar.precision(), 2);
    assert_eq!(
        pool::parse_price_directive("2024-01-01 AAPL 5 AAPL", false, false).unwrap_err().msg,
        "A price directive may not use the same commodity for both source and price: AAPL"
    );
}

#[test]
fn time_units_and_colon() {
    fresh();
    let x = amt("1.5h");
    assert_eq!(x.to_fullstring(), "5400s");
    assert_eq!(x.unreduced().to_string(), "1.50h");
    let y = amt("90s");
    assert_eq!(y.unreduced().to_string(), "1.5m");
    let z = amt("45m");
    assert_eq!(z.unreduced().to_string(), "45.0m");
    let mut total = x.clone();
    total.add(&y).unwrap();
    total.add(&z).unwrap();
    assert_eq!(total.unreduced().to_string(), "2.27h");
    commodity::set_time_colon_by_default(true);
    assert_eq!(total.unreduced().to_string(), "2:16h");
    assert_eq!(x.unreduced().to_string(), "1:30h");
    assert_eq!(y.unreduced().to_string(), "1:30m");
    assert_eq!(z.unreduced().to_string(), "45:0m");
    commodity::set_time_colon_by_default(false);
    pool::find("h").unwrap().add_flags(STYLE_TIME_COLON);
    assert_eq!(x.unreduced().to_string(), "1:30h");
}

#[test]
fn conversion_fixture() {
    fresh();
    conversion_directive(" 1.00 kg = 1000 g").unwrap();
    conversion_directive(" 100 apple = 48 kcal").unwrap();
    let x = amt("1.5 kg");
    assert_eq!(x.to_string(), "1500 g");
    assert_eq!(x.unreduced().to_string(), "1.50 kg");
    assert_eq!(amt("250 g").unreduced().to_string(), "250 g");
    let apples = amt("225 apple");
    assert_eq!(apples.to_string(), "108 kcal");
    assert_eq!(apples.unreduced().to_string(), "225 apple");
    let sum = x.plus(&amt("250 g")).unwrap().plus(&amt("0.4 kg")).unwrap();
    assert_eq!(sum.unreduced().to_string(), "2.15 kg");
    let kg = pool::find("kg").unwrap();
    let g = pool::find("g").unwrap();
    assert_eq!(amt("2 kg").value(None, Some(&g)).unwrap().to_string(), "2000 g");
    assert!(kg.has_flags(commodity::NOMARKET));
    assert_eq!(
        Amount::parse_conversion("1 g", "0.001 kg").unwrap_err().msg,
        "Commodity conversion would create a cycle"
    );
}

#[test]
fn lot_per_unit_and_fuzzy_match() {
    fresh();
    let three = amt("3 AAPL");
    let cost = Amount::parse_str("$350.00", PARSE_NO_MIGRATE).unwrap();
    let bd = pool::exchange(&three, &cost, false, true, Some(day(2024, 3, 1)), None, None).unwrap();
    assert_eq!(bd.amount.to_string(), "3 AAPL {$116.666667} [2024/03/01]");
    assert_eq!(bd.final_cost.to_string(), "$350");
    let sold = amt("-3 AAPL {$116.67} [2024-03-01]");
    assert_eq!(sold.commodity(), bd.amount.commodity());

    amt("$360.00");
    let a = amt("2 MSFT {$10.00}");
    let b = amt("2 MSFT {$10.001}");
    assert_ne!(a.commodity(), b.commodity());
    let mut bal = Balance::new();
    bal.add_amount(&b).unwrap();
    bal.add_amount(&a).unwrap();
    let shown: Vec<String> = bal.sorted_amounts().iter().map(|x| x.to_string()).collect();
    assert_eq!(shown, ["2 MSFT {$10.00}", "2 MSFT {$10.001}"]);
}

#[test]
fn lot_identity_and_strip() {
    fresh();
    amt("$480.00");
    let buy = pool::exchange(
        &amt("10 AAPL"),
        &Amount::parse_str("$105.00", PARSE_NO_MIGRATE).unwrap(),
        true,
        true,
        Some(day(2024, 1, 15)),
        None,
        None,
    )
    .unwrap();
    assert_eq!(buy.amount.to_string(), "10 AAPL {$105.00} [2024/01/15]");
    let user = amt("-4 AAPL {$105.00}");
    assert_ne!(user.commodity(), buy.amount.commodity());
    let mut bal = Balance::new();
    bal.add_amount(&buy.amount).unwrap();
    bal.add_amount(&user).unwrap();
    assert_eq!(bal.len(), 2);
    let plain = bal.strip_annotations(&KeepDetails::default());
    assert_eq!(plain.sorted_amounts()[0].to_string(), "6 AAPL");
    let actual = bal.strip_annotations(&KeepDetails::new(true, true, true, true));
    let shown: Vec<String> = actual.sorted_amounts().iter().map(|x| x.to_string()).collect();
    assert_eq!(shown, ["10 AAPL", "-4 AAPL {$105.00}"]);
    let prices = bal.strip_annotations(&KeepDetails::new(true, false, false, false));
    assert_eq!(prices.sorted_amounts()[0].to_string(), "6 AAPL {$105.00}");
    let fixed = amt("2 AAPL {=$100.00}");
    assert_eq!(fixed.to_string(), "2 AAPL {=$100.00}");
    assert_eq!(fixed.value(None, None).unwrap().to_string(), "$200.00");
    assert_eq!(
        Amount::parse_str("5 AAPL {{$560}}", 0).unwrap().annotation().unwrap().price.as_ref().unwrap().to_string(),
        "$112.00"
    );
}

#[test]
fn exchange_multihop_fixture() {
    fresh();
    price("2024-01-01 AAPL $100");
    price("2024-02-01 AAPL $110.5");
    price("2024-03-01 AAPL $120");
    price("2024-03-01 AAPL $125");
    price("2024-01-01 EUR $1.10");
    price("2024-01-01 GBP 1.2 EUR");
    amt("100 EUR");
    let eur = pool::find("EUR").unwrap();
    assert_eq!(amt("15 AAPL").value(None, Some(&eur)).unwrap().to_string(), "1705 EUR");
    assert_eq!(amt("$-1610").value(None, Some(&eur)).unwrap().to_string(), "-1464 EUR");
    assert_eq!(amt("2 GBP").value(None, None).unwrap().to_string(), "2 EUR");
    let jpy = pool::find_or_create("JPY");
    assert!(amt("5 AAPL").value(None, Some(&jpy)).is_none());
    let pp = pool::find("AAPL").unwrap().find_price(None, Some(day(2024, 2, 15)), None).unwrap();
    assert_eq!(pp.price.to_string(), "$110.5");
}

#[test]
fn value_is_one_hop() {
    fresh();
    price("2024-01-01 AAPL $100.00");
    price("2024-02-01 AAPL $200.00");
    price("2024-03-01 AAPL $300.00");
    price("2024-01-01 EUR $2.00");
    price("2024-02-01 XYZ 3 AAPL");
    amt("1 AAPL");
    assert_eq!(amt("10 XYZ").value(None, None).unwrap().to_string(), "30 AAPL");
    assert!(amt("1 AAPL").value(None, None).is_none());
    assert!(amt("5 QQQ").value(None, None).is_none());
    let dollar = pool::find("$").unwrap();
    assert_eq!(amt("1 AAPL").value(None, Some(&dollar)).unwrap().to_string(), "$300.00");
    assert_eq!(amt("1 AAPL").value(Some(day(2024, 2, 15)), Some(&dollar)).unwrap().to_string(), "$200.00");
}

#[test]
fn price_same_time_later_wins() {
    fresh();
    price("2024-01-01 10:00:00 AAPL $100");
    price("2024-01-01 10:00:00 AAPL $101");
    price("2024-01-01 18:00:00 AAPL $105");
    let a = pool::find("AAPL").unwrap();
    let all = a.map_prices(None, None, false);
    let shown: Vec<String> = all.iter().map(|(w, p)| format!("{} {}", w, p)).collect();
    assert_eq!(shown, ["2024/01/01 10:00:00 $101", "2024/01/01 18:00:00 $105"]);
    let noon = DateTime::from_date_hms(Date::from_ymd(2024, 1, 1).unwrap(), 12, 0, 0);
    assert_eq!(a.find_price(None, Some(noon), None).unwrap().price.to_string(), "$101");
    assert!(a.find_price(None, Some(day(2024, 1, 1)), None).is_none());
}

#[test]
fn bare_price_and_bare_default() {
    fresh();
    price("2024-01-01 AAPL 5");
    assert_eq!(amt("2 AAPL").value(None, None).unwrap().to_string(), "10");
    default_commodity_directive("1.000,00").unwrap();
    assert_eq!(amt("1234,5").to_string(), "1.234,5");
}
