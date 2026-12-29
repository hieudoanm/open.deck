package io.github.hieudoanm.open.deck.app

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch

private val Accent = Color(0xFF3B82F6)
private val SurfaceCard = Color(0xFF1C1F24)
private val Muted = Color(0xFF8A919C)
private val Faint = Color(0xFF5C636E)

/** Saved window layouts on the desktop host — `GET/POST/DELETE /workspaces`
 *  plus `POST /workspaces/{id}/restore` (omni Workspaces parity). */
@Composable
fun WorkspacesScreen(vm: DeckViewModel) {
    var data by remember { mutableStateOf<WorkspacesResponse?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    var notice by remember { mutableStateOf<String?>(null) }
    var busyId by remember { mutableStateOf<String?>(null) }
    var saveOpen by remember { mutableStateOf(false) }
    var saveName by remember { mutableStateOf("") }
    var deleteTarget by remember { mutableStateOf<Workspace?>(null) }
    val scope = rememberCoroutineScope()

    suspend fun load() {
        if (vm.connState == ConnState.CONNECTED && vm.host.isNotBlank()) {
            try {
                data = HostApi(vm.host, vm.port, vm.token, vm.secure).workspaces()
                error = null
            } catch (_: Exception) {
                error = "Unable to load workspaces"
            }
        }
    }

    LaunchedEffect(vm.connState) {
        while (isActive) {
            load()
            delay(5000)
        }
    }

    val supported = data?.supported != false
    val needsPermission = data?.permission == "needed"

    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(24.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Header("WORKSPACES", "${data?.workspaces?.size ?: 0} saved")
        if (needsPermission) {
            Text(
                "Grant Accessibility permission to the server to restore windows",
                fontSize = 11.sp,
                color = Color(0xFFF59E0B),
            )
        }
        when {
            error != null -> EmptyState("Workspaces unavailable", error!!)
            data?.supported == false -> EmptyState(
                "Unsupported",
                "Window management is not available on this host",
            )
            data != null && data!!.workspaces.isEmpty() -> EmptyState(
                "No layouts",
                "Save the current window arrangement",
            )
            else -> Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                data?.workspaces?.forEach { ws ->
                    WorkspaceRow(
                        ws,
                        busy = busyId == ws.id,
                        enabled = busyId == null && !needsPermission,
                        onRestore = {
                            scope.launch {
                                busyId = ws.id
                                notice = null
                                try {
                                    val r = HostApi(vm.host, vm.port, vm.token, vm.secure)
                                        .restoreWorkspace(ws.id)
                                    notice = "Placed ${r.placed}/${r.placed + r.failed} windows" +
                                        (if (r.launched.isNotEmpty()) " · launched ${r.launched.size}" else "") +
                                        (if (r.failedLaunch.isNotEmpty())
                                            " · failed: ${r.failedLaunch.joinToString()}" else "")
                                } catch (e: Exception) {
                                    error = e.message
                                } finally {
                                    busyId = null
                                }
                            }
                        },
                        onDelete = { deleteTarget = ws },
                    )
                }
            }
        }
        Button(
            onClick = {
                saveName = "Workspace ${(data?.workspaces?.size ?: 0) + 1}"
                saveOpen = true
            },
            enabled = busyId == null && supported,
            modifier = Modifier.fillMaxWidth(),
        ) {
            Text("Save current layout")
        }
        notice?.let {
            Text(it, fontSize = 11.sp, color = Color(0xFF34D399))
        }
    }

    if (saveOpen) {
        AlertDialog(
            onDismissRequest = { saveOpen = false },
            title = { Text("Save workspace") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(
                        "Captures the current window arrangement on the desktop.",
                        fontSize = 12.sp,
                        color = Muted,
                    )
                    OutlinedTextField(
                        value = saveName,
                        onValueChange = { saveName = it },
                        singleLine = true,
                    )
                }
            },
            confirmButton = {
                TextButton(onClick = {
                    saveOpen = false
                    val name = saveName.trim().ifEmpty { "Workspace" }
                    scope.launch {
                        busyId = "save"
                        try {
                            HostApi(vm.host, vm.port, vm.token, vm.secure).captureWorkspace(name)
                            load()
                        } catch (e: Exception) {
                            error = e.message
                        } finally {
                            busyId = null
                        }
                    }
                }) { Text("Save") }
            },
            dismissButton = {
                TextButton(onClick = { saveOpen = false }) { Text("Cancel") }
            },
        )
    }

    deleteTarget?.let { target ->
        AlertDialog(
            onDismissRequest = { deleteTarget = null },
            title = { Text("Delete \"${target.name}\"?") },
            confirmButton = {
                TextButton(onClick = {
                    val t = deleteTarget
                    deleteTarget = null
                    if (t != null) {
                        scope.launch {
                            busyId = t.id
                            try {
                                HostApi(vm.host, vm.port, vm.token, vm.secure).deleteWorkspace(t.id)
                                load()
                            } catch (e: Exception) {
                                error = e.message
                            } finally {
                                busyId = null
                            }
                        }
                    }
                }) { Text("Delete", color = Color.Red) }
            },
            dismissButton = {
                TextButton(onClick = { deleteTarget = null }) { Text("Cancel") }
            },
        )
    }
}

@Composable
private fun WorkspaceRow(
    ws: Workspace,
    busy: Boolean,
    enabled: Boolean,
    onRestore: () -> Unit,
    onDelete: () -> Unit,
) {
    Surface(color = SurfaceCard, shape = MaterialTheme.shapes.medium) {
        Row(
            Modifier.fillMaxWidth().padding(12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Column(Modifier.weight(1f)) {
                Text(ws.name, fontSize = 14.sp, maxLines = 1)
                Text(
                    "${ws.windows.size} windows",
                    fontSize = 11.sp,
                    fontFamily = FontFamily.Monospace,
                    color = Muted,
                )
            }
            TextButton(onClick = onRestore, enabled = enabled && !busy) {
                Text("Restore", fontSize = 12.sp, color = Accent)
            }
            TextButton(onClick = onDelete, enabled = enabled) {
                Text("Delete", fontSize = 12.sp, color = Color.Red)
            }
        }
    }
}

@Composable
private fun Header(title: String, trailing: String) {
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Text(
            title,
            fontSize = 10.sp,
            color = Muted,
            letterSpacing = 1.5.sp,
        )
        Spacer(Modifier.weight(1f))
        Text(trailing, fontSize = 10.sp, fontFamily = FontFamily.Monospace, color = Faint)
    }
}

@Composable
private fun EmptyState(title: String, subtitle: String) {
    Column(
        Modifier.fillMaxWidth().padding(vertical = 48.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Text(title, color = Muted)
        Text(subtitle, fontSize = 12.sp, color = Faint)
    }
}
