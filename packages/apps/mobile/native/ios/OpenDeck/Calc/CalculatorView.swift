import SwiftUI

/// Scientific calculator — expression state lives on `DeckModel` so the
/// Converter page reads the same input (web `CalculatorView` parity).
struct CalculatorView: View {
    @ObservedObject var model: DeckModel

    enum Kind { case sci, mem, num, op, del, clear, eq }
    struct Btn {
        let label: String
        var append: String? = nil
        let kind: Kind
        var span = 1
    }

    private static let rows: [[Btn]] = [
        [Btn(label: "sin(", kind: .sci), Btn(label: "cos(", kind: .sci),
         Btn(label: "tan(", kind: .sci), Btn(label: "AC", kind: .mem),
         Btn(label: "+/-", kind: .mem), Btn(label: "%", kind: .mem),
         Btn(label: "÷", kind: .op), Btn(label: "⌫", kind: .del)],
        [Btn(label: "log(", kind: .sci), Btn(label: "ln(", kind: .sci),
         Btn(label: "√(", kind: .sci), Btn(label: "7", kind: .num),
         Btn(label: "8", kind: .num), Btn(label: "9", kind: .num),
         Btn(label: "×", kind: .op), Btn(label: "C", kind: .clear)],
        [Btn(label: "π", kind: .sci), Btn(label: "e", kind: .sci),
         Btn(label: "^", kind: .sci), Btn(label: "4", kind: .num),
         Btn(label: "5", kind: .num), Btn(label: "6", kind: .num),
         Btn(label: "-", kind: .op), Btn(label: "", kind: .mem)],
        [Btn(label: "x²", append: "^2", kind: .sci),
         Btn(label: "10^", append: "10**", kind: .sci),
         Btn(label: "n!", append: "!", kind: .sci),
         Btn(label: "1", kind: .num), Btn(label: "2", kind: .num),
         Btn(label: "3", kind: .num), Btn(label: "+", kind: .op),
         Btn(label: "=", kind: .eq)],
        [Btn(label: "(", kind: .sci), Btn(label: ")", kind: .sci),
         Btn(label: "", kind: .mem), Btn(label: "0", kind: .num, span: 2),
         Btn(label: ".", kind: .num), Btn(label: "", kind: .mem),
         Btn(label: "", kind: .mem), Btn(label: "", kind: .mem)],
    ]

    var body: some View {
        VStack(spacing: DeckTheme.Spacing.md) {
            Text("CALCULATOR")
                .font(.caption.weight(.semibold))
                .foregroundStyle(DeckTheme.muted)
                .tracking(1.5)
                .frame(maxWidth: .infinity, alignment: .leading)
            Spacer()
            VStack(spacing: DeckTheme.Spacing.sm) {
                Text(model.expression.isEmpty ? "0" : model.expression)
                    .font(.system(size: 26, weight: .light, design: .monospaced))
                    .foregroundStyle(model.expression == "Error" ? Color.red : .white)
                    .frame(maxWidth: .infinity, alignment: .trailing)
                    .lineLimit(1)
                GeometryReader { geo in
                    // 8 columns; spacing 4 between them.
                    let w = (geo.size.width - 7 * 4) / 8
                    VStack(spacing: 4) {
                        ForEach(Array(Self.rows.enumerated()), id: \.offset) { _, row in
                            HStack(spacing: 4) {
                                ForEach(Array(row.enumerated()), id: \.offset) { _, b in
                                    if b.label.isEmpty {
                                        Color.clear.frame(width: w, height: 36)
                                    } else {
                                        CalcKey(btn: b) { click(b) }
                                            .frame(width: w * CGFloat(b.span) + 4 * CGFloat(b.span - 1), height: 36)
                                    }
                                }
                            }
                        }
                    }
                    .frame(maxWidth: .infinity)
                }
                .frame(maxHeight: .infinity)
            }
            .padding(DeckTheme.Spacing.md)
            .background(DeckTheme.surface, in: RoundedRectangle(cornerRadius: 16))
            Spacer()
        }
        .padding(DeckTheme.Spacing.lg)
    }

    private func click(_ b: Btn) {
        switch b.kind {
        case .mem where b.label == "AC": model.expression = ""
        case .mem where b.label == "+/-": negate()
        case .eq: equals()
        case .clear: model.expression = ""
        case .del: model.expression = String(model.expression.dropLast())
        case .mem: break
        default: model.expression += b.append ?? b.label
        }
    }

    private func negate() {
        let e = model.expression
        guard let range = e.range(of: #"\d+\.?\d*$"#, options: .regularExpression) else { return }
        model.expression = String(e[..<range.lowerBound]) + "(-" + e[range] + ")"
    }

    private func equals() {
        model.expression = Expr.eval(model.expression).map(Expr.format) ?? "Error"
    }
}

private struct CalcKey: View {
    let btn: CalculatorView.Btn
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Text(btn.label)
                .font(.system(size: btn.kind == .num || btn.kind == .op || btn.kind == .eq ? 14 : 10))
                .fontWeight(btn.kind == .eq ? .semibold : .regular)
                .foregroundStyle(foreground)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .background(background, in: RoundedRectangle(cornerRadius: 8))
        }
        .buttonStyle(.plain)
    }

    private var background: Color {
        switch btn.kind {
        case .eq: return DeckTheme.accent
        default: return DeckTheme.surfaceRaised
        }
    }

    private var foreground: Color {
        switch btn.kind {
        case .eq: return .white
        case .mem: return DeckTheme.faint
        case .sci: return DeckTheme.muted
        default: return .white
        }
    }
}
