import SwiftUI

/// Unit converter with its own value input.
struct ConverterView: View {
    @State private var input = "1"
    @State private var categoryKey = "length"
    @State private var fromUnit = converterCategory("length").defaultFrom
    @State private var toUnit = converterCategory("length").defaultTo

    private var config: ConverterCategory { converterCategory(categoryKey) }

    var body: some View {
        let inputNum = Double(input) ?? 0
        let isRomanFrom = categoryKey == "roman" && fromUnit == "roman"
        let result = isRomanFrom
            ? (romanToArabic(input).map(String.init) ?? "Error")
            : config.convert(inputNum, fromUnit, toUnit)
        let numResult = Double(result)
        let formattedResult = numResult.map(formatNumber) ?? result

        VStack(spacing: DeckTheme.Spacing.md) {
            Text("CONVERTER")
                .font(.caption.weight(.semibold))
                .foregroundStyle(DeckTheme.muted)
                .tracking(1.5)
                .frame(maxWidth: .infinity, alignment: .leading)
            Spacer()
            VStack(spacing: DeckTheme.Spacing.md) {
                // Category chips.
                LazyVGrid(
                    columns: [GridItem(.adaptive(minimum: 72), spacing: 4)],
                    spacing: 4
                ) {
                    ForEach(converterCategories, id: \.key) { c in
                        let selected = categoryKey == c.key
                        Text(c.label)
                            .font(.caption2)
                            .foregroundStyle(selected ? .white : DeckTheme.muted)
                            .padding(.horizontal, 10)
                            .padding(.vertical, 4)
                            .background(
                                selected ? DeckTheme.accent : DeckTheme.surfaceRaised,
                                in: Capsule()
                            )
                            .onTapGesture { switchCategory(c.key) }
                    }
                }

                TextField("Value", text: $input)
                    .textFieldStyle(.roundedBorder)
                    .font(.system(.body, design: .monospaced))
                    .autocorrectionDisabled()
                    .textInputAutocapitalization(.never)

                unitRow(value: fromUnit, onPick: { fromUnit = $0 },
                        amount: isRomanFrom ? (input.isEmpty ? "0" : input) : formatNumber(inputNum))

                Button(action: swap) {
                    Text("⇅")
                        .font(.callout)
                        .foregroundStyle(DeckTheme.muted)
                        .frame(width: 28, height: 28)
                        .background(DeckTheme.surfaceRaised, in: Circle())
                }
                .buttonStyle(.plain)
                .frame(maxWidth: .infinity)

                unitRow(value: toUnit, onPick: { toUnit = $0 },
                        amount: formattedResult, isError: result == "Error")
            }
            .padding(DeckTheme.Spacing.lg)
            .background(DeckTheme.surface, in: RoundedRectangle(cornerRadius: 16))
            Spacer()
        }
        .padding(DeckTheme.Spacing.lg)
    }

    private func switchCategory(_ key: String) {
        let c = converterCategory(key)
        categoryKey = key
        fromUnit = c.defaultFrom
        toUnit = c.defaultTo
    }

    private func swap() {
        let u = fromUnit
        fromUnit = toUnit
        toUnit = u
    }

    private func unitRow(value: String, onPick: @escaping (String) -> Void,
                         amount: String, isError: Bool = false) -> some View {
        HStack {
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 4) {
                    ForEach(config.units, id: \.key) { u in
                        Text(u.label)
                            .font(.caption)
                            .foregroundStyle(u.key == value ? DeckTheme.accent : DeckTheme.faint)
                            .padding(.horizontal, 6)
                            .padding(.vertical, 4)
                            .contentShape(Rectangle())
                            .onTapGesture { onPick(u.key) }
                    }
                }
            }
            Text(amount)
                .font(.system(size: 20, weight: .light, design: .monospaced))
                .foregroundStyle(isError ? Color.red : .white)
                .lineLimit(1)
        }
        .padding(.horizontal, DeckTheme.Spacing.md)
        .padding(.vertical, DeckTheme.Spacing.sm)
        .background(DeckTheme.surfaceRaised, in: RoundedRectangle(cornerRadius: 8))
    }
}
