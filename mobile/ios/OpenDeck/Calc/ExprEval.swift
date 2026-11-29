import Foundation

/// Recursive-descent evaluator for the calculator expression language.
/// Web `CalculatorView.calculate` parity: + - * / ^ ** ( ) !, functions
/// sin/cos/tan (degrees), log (log10), ln, √/sqrt, constants π and e.
/// Returns nil on any parse/eval error (web shows "Error").
enum Expr {
    static func eval(_ src: String) -> Double? {
        guard !src.trimmingCharacters(in: .whitespaces).isEmpty else { return nil }
        do {
            var parser = Parser(toks: try tokenize(src))
            let v = try parser.parseExpr()
            return parser.atEnd ? v : nil
        } catch {
            return nil
        }
    }

    /// Web `String(number)`-ish formatting for calculator results.
    static func format(_ v: Double) -> String {
        if v.isNaN || v.isInfinite { return "Error" }
        if v == v.rounded() && abs(v) < 1e15 { return String(format: "%.0f", v) }
        if abs(v) >= 1e-4 && abs(v) < 1e15 {
            var s = String(format: "%.10f", v)
            while s.hasSuffix("0") { s.removeLast() }
            if s.hasSuffix(".") { s.removeLast() }
            return s == "-0" ? "0" : s
        }
        return String(format: "%.6e", v)
    }

    private enum Tok { case num, ident, op, end }
    private struct Token { let kind: Tok; let text: String }

    private static func tokenize(_ s: String) throws -> [Token] {
        var out: [Token] = []
        var i = s.startIndex
        while i < s.endIndex {
            let c = s[i]
            if c.isWhitespace { i = s.index(after: i); continue }
            if c.isNumber || c == "." {
                var j = i
                while j < s.endIndex && (s[j].isNumber || s[j] == ".") { j = s.index(after: j) }
                out.append(Token(kind: .num, text: String(s[i..<j])))
                i = j
                continue
            }
            switch c {
            case "×": out.append(Token(kind: .op, text: "*"))
            case "÷": out.append(Token(kind: .op, text: "/"))
            case "^": out.append(Token(kind: .op, text: "^"))
            case "√": out.append(Token(kind: .ident, text: "sqrt"))
            case "π": out.append(Token(kind: .ident, text: "pi"))
            case "e":
                out.append(Token(kind: .ident, text: "e"))
            case "+", "-", "*", "/", "%", "!", "(", ")", ",":
                out.append(Token(kind: .op, text: String(c)))
            default:
                if c.isLetter {
                    var j = i
                    while j < s.endIndex && s[j].isLetter { j = s.index(after: j) }
                    out.append(Token(kind: .ident, text: s[i..<j].lowercased()))
                    i = j
                    continue
                }
                throw EvalError.badChar
            }
            i = s.index(after: i)
        }
        out.append(Token(kind: .end, text: ""))
        return out
    }

    private enum EvalError: Error { case badChar, parse(String) }

    private struct Parser {
        var toks: [Token]
        var pos = 0
        var atEnd: Bool { toks[pos].kind == .end }

        mutating func parseExpr() throws -> Double {
            var v = try parseTerm()
            while true {
                if eat("+") { v += try parseTerm() }
                else if eat("-") { v -= try parseTerm() }
                else { return v }
            }
        }

        private mutating func parseTerm() throws -> Double {
            var v = try parsePower()
            while true {
                if eat("*") { v *= try parsePower() }
                else if eat("/") { v /= try parsePower() }
                else { return v }
            }
        }

        private mutating func parsePower() throws -> Double {
            let base = try parseUnary()
            if eat("^") { return pow(base, try parsePower()) }
            // '**' arrives as two '*' ops.
            if peekIs("*") && peekNextIs("*") {
                pos += 2
                return pow(base, try parsePower())
            }
            return base
        }

        private mutating func parseUnary() throws -> Double {
            if eat("-") { return -(try parseUnary()) }
            if eat("+") { return try parseUnary() }
            return try parsePostfix()
        }

        private mutating func parsePostfix() throws -> Double {
            var v = try parsePrimary()
            while eat("!") { v = try factorial(v) }
            return v
        }

        private mutating func parsePrimary() throws -> Double {
            let t = toks[pos]
            switch t.kind {
            case .num:
                pos += 1
                guard let v = Double(t.text) else { throw EvalError.parse("num") }
                return v
            case .ident:
                pos += 1
                switch t.text {
                case "pi": return .pi
                case "e": return M_E
                case "sin", "cos", "tan", "log", "ln", "sqrt":
                    try expect("(")
                    let a = try parseExpr()
                    try expect(")")
                    switch t.text {
                    case "sin": return sin(a * .pi / 180)
                    case "cos": return cos(a * .pi / 180)
                    case "tan": return tan(a * .pi / 180)
                    case "log": return log10(a)
                    case "ln": return log(a)
                    default: return sqrt(a)
                    }
                default: throw EvalError.parse("ident \(t.text)")
                }
            case .op where t.text == "(":
                pos += 1
                let v = try parseExpr()
                try expect(")")
                return v
            default:
                throw EvalError.parse("unexpected")
            }
        }

        private func factorial(_ n: Double) throws -> Double {
            guard n == n.rounded(), n >= 0, n <= 170 else { return .nan }
            var r = 1.0
            for k in 2...Int(n) { r *= Double(k) }
            return r
        }

        private func peekIs(_ op: String) -> Bool {
            toks[pos].kind == .op && toks[pos].text == op
        }
        private func peekNextIs(_ op: String) -> Bool {
            toks.indices.contains(pos + 1) &&
                toks[pos + 1].kind == .op && toks[pos + 1].text == op
        }
        private mutating func eat(_ op: String) -> Bool {
            if peekIs(op) { pos += 1; return true }
            return false
        }
        private mutating func expect(_ op: String) throws {
            if !eat(op) { throw EvalError.parse("expected \(op)") }
        }
    }
}
