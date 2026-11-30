package io.github.hieudoanm.open.deck.app

import kotlin.math.*

/** Recursive-descent evaluator for the calculator expression language.
 *  Web `CalculatorView.calculate` parity: + - * / ^ ** ( ) !, functions
 *  sin/cos/tan (degrees), log (log10), ln, √/sqrt, constants π and e.
 *  Returns null on any parse/eval error (web shows "Error"). */
object Expr {
    fun eval(src: String): Double? {
        if (src.isBlank()) return null
        return try {
            val p = Parser(Tokenizer(src).tokenize())
            val v = p.parseExpr()
            if (p.atEnd()) v else null
        } catch (_: Exception) {
            null
        }
    }

    /** Web `String(number)`-ish formatting for calculator results. */
    fun format(v: Double): String = when {
        v.isNaN() || v.isInfinite() -> "Error"
        v == floor(v) && abs(v) < 1e15 -> "%.0f".format(v)
        abs(v) in 1e-4..1e15 -> {
            var s = "%.10f".format(v).trimEnd('0').trimEnd('.')
            if (s == "-0") "0" else s
        }
        else -> "%.6e".format(v)
    }

    private enum class Tok { NUM, IDENT, OP, END }

    private data class Token(val kind: Tok, val text: String)

    private class Tokenizer(private val s: String) {
        private var i = 0
        fun tokenize(): List<Token> {
            val out = mutableListOf<Token>()
            while (i < s.length) {
                val c = s[i]
                when {
                    c.isWhitespace() -> i++
                    c.isDigit() || c == '.' -> out += num()
                    c == '×' -> { out += Token(Tok.OP, "*"); i++ }
                    c == '÷' -> { out += Token(Tok.OP, "/"); i++ }
                    c == '^' -> { out += Token(Tok.OP, "^"); i++ }
                    c == '√' -> { out += Token(Tok.IDENT, "sqrt"); i++ }
                    c == 'π' -> { out += Token(Tok.IDENT, "pi"); i++ }
                    c == 'e' && (i + 1 == s.length || !s[i + 1].isLetterOrDigit()) -> {
                        out += Token(Tok.IDENT, "e"); i++
                    }
                    c.isLetter() -> out += ident()
                    c in "+-*/%!()," -> { out += Token(Tok.OP, c.toString()); i++ }
                    else -> throw IllegalArgumentException("bad char $c")
                }
            }
            out += Token(Tok.END, "")
            return out
        }

        private fun num(): Token {
            val start = i
            while (i < s.length && (s[i].isDigit() || s[i] == '.')) i++
            return Token(Tok.NUM, s.substring(start, i))
        }

        private fun ident(): Token {
            val start = i
            while (i < s.length && s[i].isLetter()) i++
            return Token(Tok.IDENT, s.substring(start, i).lowercase())
        }
    }

    private class Parser(private val toks: List<Token>) {
        private var pos = 0
        fun atEnd() = toks[pos].kind == Tok.END

        private fun peek() = toks[pos]
        private fun eat(op: String): Boolean {
            if (peek().kind == Tok.OP && peek().text == op) { pos++; return true }
            return false
        }
        private fun expect(op: String) {
            if (!eat(op)) throw IllegalArgumentException("expected $op")
        }

        fun parseExpr(): Double {
            var v = parseTerm()
            while (true) {
                v = when {
                    eat("+") -> v + parseTerm()
                    eat("-") -> v - parseTerm()
                    else -> return v
                }
            }
        }

        private fun parseTerm(): Double {
            var v = parsePower()
            while (true) {
                v = when {
                    eat("*") -> v * parsePower()
                    eat("/") -> v / parsePower()
                    else -> return v
                }
            }
        }

        private fun parsePower(): Double {
            val base = parseUnary()
            // '^' or '**' — '**' tokenizes as two '*' ops; handle by checking text.
            if (peek().kind == Tok.OP && (peek().text == "^" || peek().text == "**")) {
                pos++
                return base.pow(parsePower())
            }
            // '**' arrives as '*' '*' — detect double-star before term-level '*'.
            if (peek().kind == Tok.OP && peek().text == "*" &&
                toks.getOrNull(pos + 1)?.let { it.kind == Tok.OP && it.text == "*" } == true
            ) {
                pos += 2
                return base.pow(parsePower())
            }
            return base
        }

        private fun parseUnary(): Double {
            if (eat("-")) return -parseUnary()
            if (eat("+")) return parseUnary()
            return parsePostfix()
        }

        private fun parsePostfix(): Double {
            var v = parsePrimary()
            while (eat("!")) v = factorial(v)
            return v
        }

        private fun parsePrimary(): Double {
            val t = peek()
            return when (t.kind) {
                Tok.NUM -> { pos++; t.text.toDouble() }
                Tok.IDENT -> {
                    pos++
                    when (t.text) {
                        "pi" -> PI
                        "e" -> E
                        "sin", "cos", "tan", "log", "ln", "sqrt" -> {
                            expect("(")
                            val a = parseExpr()
                            expect(")")
                            when (t.text) {
                                "sin" -> sin(Math.toRadians(a))
                                "cos" -> cos(Math.toRadians(a))
                                "tan" -> tan(Math.toRadians(a))
                                "log" -> log10(a)
                                "ln" -> ln(a)
                                else -> sqrt(a)
                            }
                        }
                        else -> throw IllegalArgumentException("unknown ident ${t.text}")
                    }
                }
                Tok.OP -> if (eat("(")) {
                    val v = parseExpr()
                    expect(")")
                    v
                } else throw IllegalArgumentException("unexpected ${t.text}")
                else -> throw IllegalArgumentException("unexpected end")
            }
        }

        private fun factorial(n: Double): Double {
            if (n != floor(n) || n < 0 || n > 170) return Double.NaN
            var r = 1.0
            for (k in 2..n.toInt()) r *= k
            return r
        }
    }
}
