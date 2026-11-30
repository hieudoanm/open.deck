package io.github.hieudoanm.open.deck.app

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlin.math.roundToInt

private val Accent = Color(0xFF3B82F6)
private val SurfaceCard = Color(0xFF1C1F24)
private val Muted = Color(0xFF8A919C)
private val Faint = Color(0xFF5C636E)
private val Danger = Color(0xFFEF4444)

@Composable
private fun Header(title: String, trailing: String) {
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
        Text(
            title,
            color = Accent,
            fontSize = 12.sp,
            fontWeight = FontWeight.Bold,
            letterSpacing = 2.sp,
        )
        Text(trailing, color = Muted, fontSize = 12.sp)
    }
}

private fun stateText(c: ControlInfo): String = when {
    !c.supported -> c.detail ?: "unsupported"
    c.kind == "toggle" -> {
        val base = if (c.on == true) "On" else "Off"
        c.detail?.let { "$base · $it" } ?: base
    }
    c.kind == "cycle" -> c.detail ?: "—"
    else -> "${c.value ?: 0}%"
}

/** Host hardware controls — `GET/POST /controls` (server `controls.rs`).
 *  Web `ControlView` parity. */
@Composable
fun ControlsScreen(vm: DeckViewModel) {
    var data by remember { mutableStateOf<ControlsResponse?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()

    LaunchedEffect(vm.connState) {
        while (isActive) {
            if (vm.connState == ConnState.CONNECTED && vm.host.isNotBlank()) {
                try {
                    data = HostApi(vm.host, vm.port, vm.token, vm.secure).controls()
                    error = null
                } catch (_: Exception) {
                    error = "unreachable"
                }
            }
            delay(5000)
        }
    }

    fun act(id: String, action: String, value: Int? = null) {
        scope.launch {
            try {
                HostApi(vm.host, vm.port, vm.token, vm.secure).controlAct(id, action, value)
            } catch (_: Exception) {
                /* surfaced on next poll */
            }
        }
    }

    val controls = data?.controls ?: emptyList()

    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(24.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Header("CONTROL", data?.platform ?: "…")
        error?.let { Text(it, color = Danger, fontSize = 12.sp) }
        if (controls.isEmpty() && error == null) {
            Text("Loading…", color = Muted, fontSize = 13.sp)
        }
        controls.chunked(2).forEach { row ->
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                row.forEach { c ->
                    Box(Modifier.weight(1f)) {
                        if (c.kind == "level") {
                            LevelTile(c) { v -> act(c.id, "set", v) }
                        } else {
                            ActionTile(c) {
                                act(c.id, if (c.kind == "cycle") "next" else "toggle")
                            }
                        }
                    }
                }
                if (row.size == 1) Spacer(Modifier.weight(1f))
            }
        }
    }
}

@Composable
private fun TileSurface(enabled: Boolean, onClick: () -> Unit, content: @Composable () -> Unit) {
    Column(
        Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(12.dp))
            .background(SurfaceCard)
            .then(if (enabled) Modifier.clickable(onClick = onClick) else Modifier)
            .padding(14.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        content()
    }
}

@Composable
private fun ActionTile(c: ControlInfo, onAct: () -> Unit) {
    val active = c.supported && c.on != false
    TileSurface(enabled = c.supported, onClick = onAct) {
        Text(c.label, color = Color.White, fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
        Text(
            stateText(c),
            color = if (c.supported) (if (active) Accent else Muted) else Faint,
            fontSize = 12.sp,
        )
    }
}

@Composable
private fun LevelTile(c: ControlInfo, onCommit: (Int) -> Unit) {
    var local by remember { mutableStateOf<Float?>(null) }
    val shown = (local ?: (c.value ?: 0).toFloat()).coerceIn(0f, 100f)
    val muted = c.on == false
    TileSurface(enabled = c.supported, onClick = {}) {
        Text(c.label, color = Color.White, fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
        Slider(
            value = shown,
            onValueChange = { local = it },
            onValueChangeFinished = {
                local?.let { onCommit(it.roundToInt()) }
                local = null
            },
            enabled = c.supported,
            modifier = Modifier.fillMaxWidth(),
        )
        Text(
            if (c.supported) "${shown.toInt()}%${if (muted) " · muted" else ""}"
            else (c.detail ?: "unsupported"),
            color = if (c.supported) Muted else Faint,
            fontSize = 12.sp,
        )
    }
}
