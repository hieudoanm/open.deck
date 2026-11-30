package io.github.hieudoanm.open.deck.app

import kotlin.math.*

/** Unit-converter categories — port of web `src/lib/convert.ts`. */

private fun rates(r: Map<String, Double>) =
    { a: Double, f: String, t: String ->
        ((a * r.getValue(t)) / r.getValue(f) * 1e6).roundToLong() / 1e6
    }

private val lengthRates = mapOf(
    "yard" to 1.0, "foot" to 3.0, "inch" to 36.0,
    "centimeter" to 91.44, "meter" to 0.9144, "kilometer" to 0.0009144,
)

private val weightRates = mapOf(
    "ton" to 1.0, "pound" to 2000.0, "ounce" to 32000.0,
    "kilogram" to 907.18474, "gram" to 907184.74, "milligram" to 907184740.0,
)

private val dataRates = mapOf(
    "bit" to 1.0, "kilobyte" to 8 * 1024.0, "megabyte" to 8 * 1024 * 1024.0,
    "gigabyte" to 8.0 * 1024 * 1024 * 1024, "terabyte" to 8.0 * 1024 * 1024 * 1024 * 1024,
)

private fun convertAngle(a: Double, f: String, t: String): Double {
    val deg = when (f) {
        "degrees" -> a
        "radians" -> a * 180 / PI
        else -> a
    }
    val v = if (t == "radians") deg * PI / 180 else deg
    return (v * 1e5).roundToLong() / 1e5
}

private fun convertTemperature(a: Double, f: String, t: String): Double {
    val c = when (f) {
        "celsius" -> a
        "fahrenheit" -> (a - 32) * 5 / 9
        "kelvin" -> a - 273.15
        else -> a
    }
    val v = when (t) {
        "celsius" -> c
        "fahrenheit" -> c * 9 / 5 + 32
        "kelvin" -> c + 273.15
        else -> c
    }
    return (v * 100).roundToLong() / 100.0
}

private const val MS_S = 1000.0
private const val MS_M = 60 * MS_S
private const val MS_H = 60 * MS_M
private const val MS_D = 24 * MS_H
private const val MS_W = 7 * MS_D
private const val MS_MONTH = 365.25 / 12 * MS_D
private const val MS_YEAR = 365.25 * MS_D

private fun timeToMs(a: Double, u: String): Double = when (u) {
    "milliseconds" -> a
    "seconds" -> a * MS_S
    "minutes" -> a * MS_M
    "hours" -> a * MS_H
    "days" -> a * MS_D
    "weeks" -> a * MS_W
    "months" -> a * MS_MONTH
    "years" -> a * MS_YEAR
    else -> a
}

private fun msToUnit(ms: Double, u: String): Double {
    val raw = when (u) {
        "milliseconds" -> ms
        "seconds" -> ms / MS_S
        "minutes" -> ms / MS_M
        "hours" -> ms / MS_H
        "days" -> ms / MS_D
        "weeks" -> ms / MS_W
        "months" -> ms / MS_MONTH
        "years" -> ms / MS_YEAR
        else -> ms
    }
    val digits = if (u == "milliseconds") 0 else 5
    val f = 10.0.pow(digits)
    return (raw * f).roundToLong() / f
}

private fun convertTime(a: Double, f: String, t: String): Double =
    msToUnit(timeToMs(a, f), t)

private const val BASE_DIGITS = "0123456789ABCDEF"

private fun toBaseDigits(n: Long, base: Int): String {
    if (n == 0L) return "0"
    val neg = n < 0
    var x = if (neg) -n else n
    val sb = StringBuilder()
    while (x > 0) {
        sb.append(BASE_DIGITS[(x % base).toInt()])
        x /= base
    }
    return (if (neg) "-" else "") + sb.reverse().toString()
}

private fun convertBase(a: Double, f: String, t: String): String {
    // The typed digits are read in `f` base, then rendered in `t` base.
    val digits = a.roundToLong().toString()
    val dec = digits.toLongOrNull(radix = f.toIntOrNull() ?: 10) ?: return "Error"
    return toBaseDigits(dec, t.toIntOrNull() ?: 10)
}

private val ROMAN_NUMERALS = listOf(
    1000 to "M", 900 to "CM", 500 to "D", 400 to "CD", 100 to "C",
    90 to "XC", 50 to "L", 40 to "XL", 10 to "X", 9 to "IX", 5 to "V",
    4 to "IV", 1 to "I",
)

fun arabicToRoman(n: Double): String {
    if (n.isNaN() || n <= 0 || n >= 4000) return "Error"
    var x = n.roundToLong()
    val sb = StringBuilder()
    for ((v, r) in ROMAN_NUMERALS) {
        while (x >= v) { sb.append(r); x -= v }
    }
    return sb.toString()
}

private val ROMAN_VALUES = mapOf(
    'I' to 1, 'V' to 5, 'X' to 10, 'L' to 50,
    'C' to 100, 'D' to 500, 'M' to 1000,
)

fun romanToArabic(s: String): Long? {
    val t = s.trim().uppercase()
    if (t.isEmpty()) return null
    var total = 0L
    var prev = 0
    for (ch in t.reversed()) {
        val v = ROMAN_VALUES[ch] ?: return null
        total += if (v < prev) -v else v
        prev = maxOf(prev, v)
    }
    return if (total > 0) total else null
}

data class UnitDef(val key: String, val label: String)

data class ConverterCategory(
    val key: String,
    val label: String,
    val units: List<UnitDef>,
    val defaultFrom: String,
    val defaultTo: String,
    /** Returns the raw result string ("Error" on failure). */
    val convert: (Double, String, String) -> String,
)

private fun rateCat(
    key: String, label: String, r: Map<String, Double>,
    units: List<UnitDef>, df: String, dt: String,
) = ConverterCategory(key, label, units, df, dt) { a, f, t ->
    rates(r)(a, f, t).toString()
}

val converterCategories: List<ConverterCategory> = listOf(
    rateCat("length", "Length", lengthRates, listOf(
        UnitDef("yard", "Yards"), UnitDef("foot", "Feet"), UnitDef("inch", "Inches"),
        UnitDef("centimeter", "Centimeters"), UnitDef("meter", "Meters"),
        UnitDef("kilometer", "Kilometers"),
    ), "kilometer", "meter"),
    rateCat("weight", "Weight", weightRates, listOf(
        UnitDef("ton", "Tons"), UnitDef("pound", "Pounds"), UnitDef("ounce", "Ounces"),
        UnitDef("kilogram", "Kilograms"), UnitDef("gram", "Grams"),
        UnitDef("milligram", "Milligrams"),
    ), "kilogram", "pound"),
    ConverterCategory("temperature", "Temperature", listOf(
        UnitDef("celsius", "Celsius"), UnitDef("fahrenheit", "Fahrenheit"),
        UnitDef("kelvin", "Kelvin"),
    ), "celsius", "fahrenheit") { a, f, t -> convertTemperature(a, f, t).toString() },
    rateCat("data", "Data", dataRates, listOf(
        UnitDef("bit", "Bit"), UnitDef("kilobyte", "Kilobyte"),
        UnitDef("megabyte", "Megabyte"), UnitDef("gigabyte", "Gigabyte"),
        UnitDef("terabyte", "Terabyte"),
    ), "megabyte", "gigabyte"),
    ConverterCategory("angle", "Angle", listOf(
        UnitDef("degrees", "Degrees"), UnitDef("radians", "Radians"),
    ), "degrees", "radians") { a, f, t -> convertAngle(a, f, t).toString() },
    ConverterCategory("time", "Time", listOf(
        UnitDef("milliseconds", "ms"), UnitDef("seconds", "Seconds"),
        UnitDef("minutes", "Minutes"), UnitDef("hours", "Hours"),
        UnitDef("days", "Days"), UnitDef("weeks", "Weeks"),
        UnitDef("months", "Months"), UnitDef("years", "Years"),
    ), "hours", "minutes") { a, f, t -> convertTime(a, f, t).toString() },
    ConverterCategory("base", "Base", listOf(
        UnitDef("2", "Base 2"), UnitDef("8", "Base 8"),
        UnitDef("10", "Base 10"), UnitDef("16", "Base 16"),
    ), "10", "2") { a, f, t -> convertBase(a, f, t) },
    ConverterCategory("roman", "Roman", listOf(
        UnitDef("arabic", "Arabic"), UnitDef("roman", "Roman"),
    ), "arabic", "roman") { a, f, t ->
        // Roman→Arabic needs the raw expression (letters) — the view handles
        // that direction; this covers Arabic→Roman and fallbacks.
        if (f == "arabic" && t == "roman") arabicToRoman(a.roundToLong().toDouble())
        else a.toString()
    },
)

fun converterCategory(key: String): ConverterCategory =
    converterCategories.first { it.key == key }

/** Web `formatNumber` for converter results. */
fun formatNumber(n: Double): String = when {
    n.isNaN() || n.isInfinite() -> n.toString()
    n == floor(n) && abs(n) < 1e15 -> String.format(java.util.Locale.US, "%,.0f", n)
    else -> {
        var s = String.format(java.util.Locale.US, "%.6f", n).trimEnd('0').trimEnd('.')
        if (s.length > 16) String.format(java.util.Locale.US, "%.4e", n) else s
    }
}
