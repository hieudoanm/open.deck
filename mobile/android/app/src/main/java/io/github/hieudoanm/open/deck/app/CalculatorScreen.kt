package io.github.hieudoanm.open.deck.app

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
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

private val SurfaceCard = Color(0xFF1C1F24)
private val BtnBg = Color(0xFF2A2E35)
private val Accent = Color(0xFF3B82F6)
private val Muted = Color(0xFF8A919C)
private val Faint = Color(0xFF5C636E)
private val Danger = Color(0xFFEF4444)

private enum class BtnKind { SCI, MEM, NUM, OP, DEL, CLEAR, EQ }

private data class CalcBtn(
    val label: String,
    val append: String? = null,
    val kind: BtnKind,
    val span: Int = 1,
)

private val ROWS = listOf(
    listOf(
        CalcBtn("sin(", kind = BtnKind.SCI), CalcBtn("cos(", kind = BtnKind.SCI),
        CalcBtn("tan(", kind = BtnKind.SCI), CalcBtn("AC", kind = BtnKind.MEM),
        CalcBtn("+/-", kind = BtnKind.MEM), CalcBtn("%", kind = BtnKind.MEM),
        CalcBtn("÷", kind = BtnKind.OP), CalcBtn("⌫", kind = BtnKind.DEL),
    ),
    listOf(
        CalcBtn("log(", kind = BtnKind.SCI), CalcBtn("ln(", kind = BtnKind.SCI),
        CalcBtn("√(", kind = BtnKind.SCI), CalcBtn("7", kind = BtnKind.NUM),
        CalcBtn("8", kind = BtnKind.NUM), CalcBtn("9", kind = BtnKind.NUM),
        CalcBtn("×", kind = BtnKind.OP), CalcBtn("C", kind = BtnKind.CLEAR),
    ),
    listOf(
        CalcBtn("π", kind = BtnKind.SCI), CalcBtn("e", kind = BtnKind.SCI),
        CalcBtn("^", kind = BtnKind.SCI), CalcBtn("4", kind = BtnKind.NUM),
        CalcBtn("5", kind = BtnKind.NUM), CalcBtn("6", kind = BtnKind.NUM),
        CalcBtn("-", kind = BtnKind.OP), CalcBtn("", kind = BtnKind.MEM),
    ),
    listOf(
        CalcBtn("x²", append = "^2", kind = BtnKind.SCI),
        CalcBtn("10^", append = "10**", kind = BtnKind.SCI),
        CalcBtn("n!", append = "!", kind = BtnKind.SCI),
        CalcBtn("1", kind = BtnKind.NUM), CalcBtn("2", kind = BtnKind.NUM),
        CalcBtn("3", kind = BtnKind.NUM), CalcBtn("+", kind = BtnKind.OP),
        CalcBtn("=", kind = BtnKind.EQ),
    ),
    listOf(
        CalcBtn("(", kind = BtnKind.SCI), CalcBtn(")", kind = BtnKind.SCI),
        CalcBtn("", kind = BtnKind.MEM), CalcBtn("0", kind = BtnKind.NUM, span = 2),
        CalcBtn(".", kind = BtnKind.NUM), CalcBtn("", kind = BtnKind.MEM),
        CalcBtn("", kind = BtnKind.MEM), CalcBtn("", kind = BtnKind.MEM),
    ),
)

/** Scientific calculator — expression state lives on `DeckViewModel` so the
 *  Converter page reads the same input (web `CalculatorView` parity). */
@Composable
fun CalculatorScreen(vm: DeckViewModel) {
    val expr = vm.expression
    val isError = expr == "Error"

    fun append(v: String) { vm.expression += v }
    fun del() { vm.expression = vm.expression.dropLast(1) }
    fun clear() { vm.expression = "" }
    fun negate() {
        val m = Regex("""(\d+\.?\d*)$""").find(vm.expression)
        vm.expression = if (m != null)
            vm.expression.dropLast(m.value.length) + "(-${m.value})" else vm.expression
    }
    fun equals() {
        vm.expression = Expr.eval(vm.expression)?.let(Expr::format) ?: "Error"
    }

    fun click(b: CalcBtn) {
        when {
            b.label == "AC" -> clear()
            b.label == "+/-" -> negate()
            b.kind == BtnKind.EQ -> equals()
            b.kind == BtnKind.CLEAR -> clear()
            b.kind == BtnKind.DEL -> del()
            b.label.isEmpty() -> Unit
            else -> append(b.append ?: b.label)
        }
    }

    Column(
        Modifier.fillMaxSize().padding(24.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text("CALCULATOR", color = Accent, fontSize = 12.sp,
                fontWeight = FontWeight.Bold, letterSpacing = 2.sp)
        }
        Box(Modifier.fillMaxWidth().weight(1f), contentAlignment = Alignment.Center) {
            CalcCard(Modifier.fillMaxWidth()) {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(
                        expr.ifEmpty { "0" },
                        color = if (isError) Danger else Color.White,
                        fontSize = 26.sp,
                        fontFamily = FontFamily.Monospace,
                        textAlign = TextAlign.End,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    ROWS.forEach { row ->
                        Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                            row.forEach { b ->
                                if (b.label.isEmpty()) {
                                    Spacer(Modifier.weight(b.span.toFloat()))
                                } else {
                                    CalcKey(b, onClick = { click(b) },
                                        modifier = Modifier.weight(b.span.toFloat()))
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun CalcCard(modifier: Modifier, content: @Composable ColumnScope.() -> Unit) {
    Column(
        modifier
            .clip(RoundedCornerShape(16.dp))
            .background(SurfaceCard)
            .padding(12.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
        content = content,
    )
}

@Composable
private fun CalcKey(b: CalcBtn, onClick: () -> Unit, modifier: Modifier = Modifier) {
    val (bg, fg) = when (b.kind) {
        BtnKind.SCI -> BtnBg to Muted
        BtnKind.MEM -> BtnBg to Faint
        BtnKind.EQ -> Accent to Color.White
        BtnKind.OP, BtnKind.DEL, BtnKind.CLEAR -> BtnBg to Color.White
        BtnKind.NUM -> BtnBg to Color.White
    }
    Box(
        modifier
            .height(36.dp)
            .clip(RoundedCornerShape(8.dp))
            .background(bg)
            .clickable(onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            b.label,
            color = fg,
            fontSize = if (b.kind == BtnKind.NUM || b.kind == BtnKind.OP || b.kind == BtnKind.EQ) 14.sp else 10.sp,
            fontWeight = if (b.kind == BtnKind.EQ) FontWeight.SemiBold else FontWeight.Normal,
            maxLines = 1,
        )
    }
}
