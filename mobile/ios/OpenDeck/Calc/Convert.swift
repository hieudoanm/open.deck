import Foundation

/// Unit-converter categories — port of web `src/lib/convert.ts`.

private func rates(_ r: [String: Double]) -> (Double, String, String) -> Double {
    { a, f, t in
        let v = (a * r[t]!) / r[f]!
        return (v * 1e6).rounded() / 1e6
    }
}

private let lengthRates: [String: Double] = [
    "yard": 1, "foot": 3, "inch": 36,
    "centimeter": 91.44, "meter": 0.9144, "kilometer": 0.0009144,
]

private let weightRates: [String: Double] = [
    "ton": 1, "pound": 2000, "ounce": 32000,
    "kilogram": 907.18474, "gram": 907184.74, "milligram": 907184740,
]

private let dataRates: [String: Double] = [
    "bit": 1, "kilobyte": 8 * 1024, "megabyte": 8 * 1024 * 1024,
    "gigabyte": 8 * 1024 * 1024 * 1024, "terabyte": 8 * 1024 * 1024 * 1024 * 1024,
]

private func convertAngle(_ a: Double, _ f: String, _ t: String) -> Double {
    let deg: Double
    switch f {
    case "degrees": deg = a
    case "radians": deg = a * 180 / .pi
    default: deg = a
    }
    let v = t == "radians" ? deg * .pi / 180 : deg
    return (v * 1e5).rounded() / 1e5
}

private func convertTemperature(_ a: Double, _ f: String, _ t: String) -> Double {
    let c: Double
    switch f {
    case "celsius": c = a
    case "fahrenheit": c = (a - 32) * 5 / 9
    case "kelvin": c = a - 273.15
    default: c = a
    }
    let v: Double
    switch t {
    case "celsius": v = c
    case "fahrenheit": v = c * 9 / 5 + 32
    case "kelvin": v = c + 273.15
    default: v = c
    }
    return (v * 100).rounded() / 100
}

private let msPerSecond = 1000.0
private let msPerMinute = 60 * msPerSecond
private let msPerHour = 60 * msPerMinute
private let msPerDay = 24 * msPerHour
private let msPerWeek = 7 * msPerDay
private let msPerMonthAvg = 365.25 / 12 * msPerDay
private let msPerYearAvg = 365.25 * msPerDay

private func timeToMs(_ a: Double, _ u: String) -> Double {
    switch u {
    case "milliseconds": return a
    case "seconds": return a * msPerSecond
    case "minutes": return a * msPerMinute
    case "hours": return a * msPerHour
    case "days": return a * msPerDay
    case "weeks": return a * msPerWeek
    case "months": return a * msPerMonthAvg
    case "years": return a * msPerYearAvg
    default: return a
    }
}

private func msToUnit(_ ms: Double, _ u: String) -> Double {
    let raw: Double
    switch u {
    case "milliseconds": raw = ms
    case "seconds": raw = ms / msPerSecond
    case "minutes": raw = ms / msPerMinute
    case "hours": raw = ms / msPerHour
    case "days": raw = ms / msPerDay
    case "weeks": raw = ms / msPerWeek
    case "months": raw = ms / msPerMonthAvg
    case "years": raw = ms / msPerYearAvg
    default: raw = ms
    }
    let digits = u == "milliseconds" ? 0 : 5
    let f = pow(10.0, Double(digits))
    return (raw * f).rounded() / f
}

private func convertTime(_ a: Double, _ f: String, _ t: String) -> Double {
    msToUnit(timeToMs(a, f), t)
}

private let baseDigits = Array("0123456789ABCDEF")

private func toBaseDigits(_ n: Int64, _ base: Int) -> String {
    if n == 0 { return "0" }
    let neg = n < 0
    var x = neg ? -n : n
    var chars: [Character] = []
    while x > 0 {
        chars.append(baseDigits[Int(x % Int64(base))])
        x /= Int64(base)
    }
    return (neg ? "-" : "") + String(chars.reversed())
}

private func convertBase(_ a: Double, _ f: String, _ t: String) -> String {
    // The typed digits are read in `f` base, then rendered in `t` base.
    let digits = String(Int64(a.rounded()))
    guard let fromBase = Int(f), let toBase = Int(t),
          let dec = Int64(digits, radix: fromBase) else { return "Error" }
    return toBaseDigits(dec, toBase)
}

private let romanNumerals: [(Int, String)] = [
    (1000, "M"), (900, "CM"), (500, "D"), (400, "CD"), (100, "C"),
    (90, "XC"), (50, "L"), (40, "XL"), (10, "X"), (9, "IX"), (5, "V"),
    (4, "IV"), (1, "I"),
]

func arabicToRoman(_ n: Double) -> String {
    if n.isNaN || n <= 0 || n >= 4000 { return "Error" }
    var x = Int64(n.rounded())
    var s = ""
    for (v, r) in romanNumerals {
        while x >= Int64(v) { s += r; x -= Int64(v) }
    }
    return s
}

private let romanValues: [Character: Int] = [
    "I": 1, "V": 5, "X": 10, "L": 50, "C": 100, "D": 500, "M": 1000,
]

func romanToArabic(_ s: String) -> Int64? {
    let t = s.trimmingCharacters(in: .whitespaces).uppercased()
    if t.isEmpty { return nil }
    var total = 0
    var prev = 0
    for ch in t.reversed() {
        guard let v = romanValues[ch] else { return nil }
        total += v < prev ? -v : v
        prev = max(prev, v)
    }
    return total > 0 ? Int64(total) : nil
}

struct UnitDef: Hashable {
    let key: String
    let label: String
}

struct ConverterCategory {
    let key: String
    let label: String
    let units: [UnitDef]
    let defaultFrom: String
    let defaultTo: String
    /// Returns the raw result string ("Error" on failure).
    let convert: (Double, String, String) -> String
}

private func rateCat(
    _ key: String, _ label: String, _ r: [String: Double],
    _ units: [UnitDef], _ df: String, _ dt: String,
) -> ConverterCategory {
    ConverterCategory(key: key, label: label, units: units,
                      defaultFrom: df, defaultTo: dt) { a, f, t in
        String(rates(r)(a, f, t))
    }
}

let converterCategories: [ConverterCategory] = [
    rateCat("length", "Length", lengthRates, [
        UnitDef(key: "yard", label: "Yards"), UnitDef(key: "foot", label: "Feet"),
        UnitDef(key: "inch", label: "Inches"), UnitDef(key: "centimeter", label: "Centimeters"),
        UnitDef(key: "meter", label: "Meters"), UnitDef(key: "kilometer", label: "Kilometers"),
    ], "kilometer", "meter"),
    rateCat("weight", "Weight", weightRates, [
        UnitDef(key: "ton", label: "Tons"), UnitDef(key: "pound", label: "Pounds"),
        UnitDef(key: "ounce", label: "Ounces"), UnitDef(key: "kilogram", label: "Kilograms"),
        UnitDef(key: "gram", label: "Grams"), UnitDef(key: "milligram", label: "Milligrams"),
    ], "kilogram", "pound"),
    ConverterCategory(key: "temperature", label: "Temperature", units: [
        UnitDef(key: "celsius", label: "Celsius"),
        UnitDef(key: "fahrenheit", label: "Fahrenheit"),
        UnitDef(key: "kelvin", label: "Kelvin"),
    ], defaultFrom: "celsius", defaultTo: "fahrenheit") { a, f, t in
        String(convertTemperature(a, f, t))
    },
    rateCat("data", "Data", dataRates, [
        UnitDef(key: "bit", label: "Bit"), UnitDef(key: "kilobyte", label: "Kilobyte"),
        UnitDef(key: "megabyte", label: "Megabyte"), UnitDef(key: "gigabyte", label: "Gigabyte"),
        UnitDef(key: "terabyte", label: "Terabyte"),
    ], "megabyte", "gigabyte"),
    ConverterCategory(key: "angle", label: "Angle", units: [
        UnitDef(key: "degrees", label: "Degrees"), UnitDef(key: "radians", label: "Radians"),
    ], defaultFrom: "degrees", defaultTo: "radians") { a, f, t in
        String(convertAngle(a, f, t))
    },
    ConverterCategory(key: "time", label: "Time", units: [
        UnitDef(key: "milliseconds", label: "ms"), UnitDef(key: "seconds", label: "Seconds"),
        UnitDef(key: "minutes", label: "Minutes"), UnitDef(key: "hours", label: "Hours"),
        UnitDef(key: "days", label: "Days"), UnitDef(key: "weeks", label: "Weeks"),
        UnitDef(key: "months", label: "Months"), UnitDef(key: "years", label: "Years"),
    ], defaultFrom: "hours", defaultTo: "minutes") { a, f, t in
        String(convertTime(a, f, t))
    },
    ConverterCategory(key: "base", label: "Base", units: [
        UnitDef(key: "2", label: "Base 2"), UnitDef(key: "8", label: "Base 8"),
        UnitDef(key: "10", label: "Base 10"), UnitDef(key: "16", label: "Base 16"),
    ], defaultFrom: "10", defaultTo: "2") { a, f, t in
        convertBase(a, f, t)
    },
    ConverterCategory(key: "roman", label: "Roman", units: [
        UnitDef(key: "arabic", label: "Arabic"), UnitDef(key: "roman", label: "Roman"),
    ], defaultFrom: "arabic", defaultTo: "roman") { a, f, t in
        // Roman→Arabic needs the raw expression (letters) — the view handles
        // that direction; this covers Arabic→Roman and fallbacks.
        if f == "arabic" && t == "roman" { return arabicToRoman(a.rounded()) }
        return String(a)
    },
]

func converterCategory(_ key: String) -> ConverterCategory {
    converterCategories.first { $0.key == key }!
}

/// Web `formatNumber` for converter results.
func formatNumber(_ n: Double) -> String {
    if n.isNaN || n.isInfinite { return String(n) }
    if n == n.rounded() && abs(n) < 1e15 {
        return n.formatted(.number.precision(.fractionLength(0)))
    }
    var s = String(format: "%.6f", n)
    while s.hasSuffix("0") { s.removeLast() }
    if s.hasSuffix(".") { s.removeLast() }
    if s.count > 16 { return String(format: "%.4e", n) }
    return s
}
