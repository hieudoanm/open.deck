package io.github.hieudoanm.open.deck.app

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

private val CardBg = Color(0xFF1C1F24)
private val RowBg = Color(0xFF2A2E35)
private val Accent = Color(0xFF3B82F6)
private val White = Color.White
private val Muted = Color(0xFF8A919C)
private val Faint = Color(0xFF5C636E)
private val Danger = Color(0xFFEF4444)

/** Unit converter with its own value input. */
@Composable
fun ConverterScreen() {
    var input by remember { mutableStateOf("1") }
    var categoryKey by remember { mutableStateOf("length") }
    var fromUnit by remember { mutableStateOf(converterCategory("length").defaultFrom) }
    var toUnit by remember { mutableStateOf(converterCategory("length").defaultTo) }

    val config = converterCategory(categoryKey)
    val inputNum = input.toDoubleOrNull() ?: 0.0
    val isRomanFrom = categoryKey == "roman" && fromUnit == "roman"
    val result = if (isRomanFrom) {
        romanToArabic(input)?.toString() ?: "Error"
    } else {
        config.convert(inputNum, fromUnit, toUnit)
    }
    val numResult = result.toDoubleOrNull()
    val formattedResult = if (numResult == null) result else formatNumber(numResult)

    fun switchCategory(key: String) {
        val c = converterCategory(key)
        categoryKey = key
        fromUnit = c.defaultFrom
        toUnit = c.defaultTo
    }

    fun swap() {
        val u = fromUnit
        fromUnit = toUnit
        toUnit = u
    }

    Column(
        Modifier.fillMaxSize().padding(24.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text("CONVERTER", color = Accent, fontSize = 12.sp,
                fontWeight = FontWeight.Bold, letterSpacing = 2.sp)
        }
        Box(Modifier.fillMaxWidth().weight(1f), contentAlignment = Alignment.Center) {
            Column(
                Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(16.dp))
                    .background(CardBg)
                    .padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                // Category chips — wrap via chunked rows.
                converterCategories.chunked(4).forEach { row ->
                    Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                        row.forEach { c ->
                            val selected = categoryKey == c.key
                            Text(
                                c.label,
                                color = if (selected) Color.White else Muted,
                                fontSize = 10.sp,
                                modifier = Modifier
                                    .clip(RoundedCornerShape(50))
                                    .background(if (selected) Accent else RowBg)
                                    .clickable { switchCategory(c.key) }
                                    .padding(horizontal = 10.dp, vertical = 4.dp),
                            )
                        }
                    }
                }

                OutlinedTextField(
                    value = input,
                    onValueChange = { input = it },
                    label = { Text("Value") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )

                UnitRow(config, fromUnit, { fromUnit = it },
                    if (isRomanFrom) input.ifEmpty { "0" } else formatNumber(inputNum))

                Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
                    Text(
                        "⇅",
                        color = Muted,
                        fontSize = 14.sp,
                        modifier = Modifier
                            .size(28.dp)
                            .clip(RoundedCornerShape(50))
                            .background(RowBg)
                            .clickable(onClick = { swap() }),
                        textAlign = TextAlign.Center,
                    )
                }

                UnitRow(config, toUnit, { toUnit = it }, formattedResult,
                    isError = result == "Error")
            }
        }
    }
}

@Composable
private fun UnitRow(
    config: ConverterCategory,
    value: String,
    onPick: (String) -> Unit,
    amount: String,
    isError: Boolean = false,
) {
    Row(
        Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(8.dp))
            .background(RowBg)
            .padding(horizontal = 12.dp, vertical = 10.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        // Unit picker: horizontal scrollable chips.
        Row(
            Modifier.weight(1f),
            horizontalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            config.units.forEach { u ->
                val selected = u.key == value
                Text(
                    u.label,
                    color = if (selected) Accent else Faint,
                    fontSize = 11.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier
                        .clip(RoundedCornerShape(6.dp))
                        .clickable { onPick(u.key) }
                        .padding(horizontal = 6.dp, vertical = 4.dp),
                )
            }
        }
        Text(
            amount,
            color = if (isError) Danger else White,
            fontSize = 20.sp,
            fontFamily = FontFamily.Monospace,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.padding(start = 8.dp),
        )
    }
}
