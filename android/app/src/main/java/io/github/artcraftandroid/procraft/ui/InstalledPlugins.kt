package io.github.artcraftandroid.procraft.ui

import android.graphics.Bitmap
import android.graphics.BitmapShader
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Shader
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.awaitLongPressOrCancellation
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChangeIgnoreConsumed
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import io.github.artcraftandroid.procraft.canvas.CanvasViewModel
import io.github.artcraftandroid.procraft.core.ItemKind
import io.github.artcraftandroid.procraft.core.PluginInfo
import io.github.artcraftandroid.procraft.core.PluginSource
import io.github.artcraftandroid.procraft.core.StoreItem
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlin.math.roundToInt

private val PluginSidebarFill get() = Color(if (Pc.light) 0xFFEAEAEC else 0xFF252526)
private val PluginSecondary get() = Color(if (Pc.light) 0xFF575761 else 0xFFBEBEC6)
private val PluginField get() = Color(if (Pc.light) 0xFFF8F8F9 else 0xFF303033)
private val PluginSelection get() = Color(if (Pc.light) 0xFFD8D8DE else 0xFF3B3B40)
private val PluginBorder get() = Color(if (Pc.light) 0xFFC9C9CF else 0xFF515155)
private val PluginRed get() = Color(if (Pc.light) 0xFFB4241F else 0xFFFFA29A)
private val PluginWarning get() = Color(if (Pc.light) 0xFF8F511E else 0xFFE4AD6F)

internal class InstalledPluginsState(val reveal: String?) {
    var selected by mutableStateOf(reveal)
    var query by mutableStateOf("")
    var compact by mutableStateOf(false)
    var details by mutableStateOf(reveal != null)
    var removing by mutableStateOf<PluginInfo?>(null)

    fun back(vm: CanvasViewModel): Boolean = when {
        removing != null -> {
            removing = null
            true
        }
        vm.askingRestrictedOff -> {
            vm.cancelRestrictedOff()
            true
        }
        compact && details -> {
            details = false
            true
        }
        else -> false
    }
}

@Composable
internal fun InstalledPluginsPage(
    vm: CanvasViewModel,
    front: StoreFront,
    state: InstalledPluginsState,
    onBack: () -> Unit,
    onImport: () -> Unit,
    onRemoved: (String) -> Unit,
) {
    LaunchedEffect(Unit) { vm.readPlugins() }
    DisposableEffect(vm) { onDispose { vm.cancelRestrictedOff() } }
    val plugins = vm.pluginList
    val current = plugins.firstOrNull { it.id == state.selected }
    val listScroll = rememberScrollState()
    val artwork = remember(front.items, front.installed, plugins) {
        plugins.associate { plugin ->
            val receipt = front.installed.values.firstOrNull { it.kind == ItemKind.PLUGIN && it.id == plugin.id && it.version == plugin.version }
            plugin.id to front.items.firstOrNull {
                it.kind == ItemKind.PLUGIN && it.id == plugin.id && it.version == plugin.version &&
                    (if (receipt != null) it.source == receipt.source else it.file.isEmpty())
            }
        }
    }

    BoxWithConstraints(Modifier.fillMaxSize()) {
        val compact = maxWidth < 680.dp
        SideEffect {
            state.compact = compact
            if (state.selected != null && current == null && plugins.isNotEmpty()) {
                state.selected = plugins.first().id
                state.details = false
            }
        }
        val inspector = current ?: plugins.firstOrNull()
        val openDetails = compact && state.details && current != null
        Column(Modifier.fillMaxSize()) {
            InstalledPluginsBar(if (openDetails) current.name else "Installed Plugins", onBack, onImport)
            PluginDivider()
            RestrictedModeRow(vm)
            PluginDivider()
            Row(Modifier.fillMaxWidth().weight(1f)) {
                if (!compact || !openDetails) {
                    PluginSidebar(
                        vm, front, plugins, artwork, state, inspector?.id, listScroll,
                        if (compact) Modifier.weight(1f) else Modifier.width(266.dp).background(PluginSidebarFill),
                    )
                }
                if (!compact) Box(Modifier.width(1.dp).fillMaxHeight().background(SEP))
                if (!compact || openDetails) {
                    Box(Modifier.weight(1f).fillMaxHeight()) {
                        if (inspector == null) {
                            Text("No plugins installed", color = PluginSecondary, fontSize = 15.sp, modifier = Modifier.align(Alignment.Center))
                        } else key(inspector.id) {
                            PluginInspector(vm, front, inspector, artwork[inspector.id]) { state.removing = inspector }
                        }
                    }
                }
            }
        }
    }
    state.removing?.let { plugin ->
        PluginConfirmation(
            "Remove Plugin?", "\"${plugin.name}\" and its settings will be removed.", "Remove",
            onCancel = { state.removing = null },
            onConfirm = {
                state.removing = null
                if (vm.removePlugin(plugin)) onRemoved(plugin.id)
            },
            destructive = true,
        )
    }
    if (vm.askingRestrictedOff) {
        PluginConfirmation(
            "Turn Off Restricted Mode?",
            "Previously enabled plugins from other publishers will resume. " + vm.plugins.fullAccessWarning(),
            "Turn Off",
            onCancel = vm::cancelRestrictedOff,
            onConfirm = { vm.changePluginsRestricted(false, sure = true) },
        )
    }
}

@Composable
private fun InstalledPluginsBar(title: String, onBack: () -> Unit, onImport: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().heightIn(min = 56.dp).padding(start = 4.dp, end = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.size(48.dp).clickable(role = Role.Button, onClick = onBack), contentAlignment = Alignment.Center) {
            Icon(PcIcons.ChevronLeft, contentDescription = "Back", tint = TITLE, modifier = Modifier.size(22.dp))
        }
        Text(title, color = TITLE, fontSize = 17.sp, fontWeight = FontWeight.SemiBold, maxLines = 1,
            overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f).padding(end = 12.dp).semantics { heading() })
        PluginButton("Import Plugin...", onClick = onImport)
    }
}

@Composable
private fun RestrictedModeRow(vm: CanvasViewModel) {
    val on = vm.pluginsRestricted
    Row(
        Modifier.fillMaxWidth().heightIn(min = 62.dp).toggleable(on, role = Role.Switch) { vm.changePluginsRestricted(it) }
            .padding(horizontal = 20.dp, vertical = 10.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(PcIcons.Lock, contentDescription = null, tint = PluginSecondary, modifier = Modifier.size(18.dp))
        Column(Modifier.weight(1f)) {
            Text("Restricted Mode", color = TITLE, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
            Text(
                if (on) "Only plugins that ship with ProCraft can run." else "Plugins from other publishers can run.",
                color = PluginSecondary, fontSize = 13.sp,
            )
        }
        Switch(on, true)
    }
}

@Composable
private fun PluginSidebar(
    vm: CanvasViewModel,
    front: StoreFront,
    plugins: List<PluginInfo>,
    artwork: Map<String, StoreItem?>,
    state: InstalledPluginsState,
    selected: String?,
    scroll: ScrollState,
    modifier: Modifier,
) {
    val key = state.query.trim()
    val shown = plugins.filter { key.isEmpty() || it.name.contains(key, ignoreCase = true) || it.publisher.contains(key, ignoreCase = true) }
    var dragged by remember { mutableStateOf<String?>(null) }
    var dragAt by remember { mutableStateOf(Offset.Zero) }
    var grab by remember { mutableStateOf(Offset.Zero) }
    var listBounds by remember { mutableStateOf(Rect.Zero) }
    val rows = remember { mutableStateMapOf<String, Rect>() }
    val keyboard = LocalSoftwareKeyboardController.current
    var reveal by remember { mutableStateOf(state.reveal) }

    fun drop(id: String) {
        dragged = null
        if (!listBounds.contains(dragAt)) return
        val to = plugins.indexOfFirst { rows[it.id]?.contains(dragAt) == true }
        if (to >= 0 && plugins[to].id != id) vm.movePlugin(id, to)
    }

    val dropNow by rememberUpdatedState(::drop)
    Column(modifier.fillMaxHeight().padding(horizontal = 10.dp)) {
        PluginSearch(state.query, onChange = { state.query = it })
        Box(Modifier.weight(1f).clipToBounds().onGloballyPositioned { listBounds = it.boundsInWindow() }) {
            Column(Modifier.kineticVerticalScroll(scroll).padding(bottom = 10.dp)) {
                if (shown.isEmpty()) {
                    Text(
                        if (plugins.isEmpty()) "No plugins installed" else "No matching plugins",
                        color = PluginSecondary, fontSize = 14.sp, modifier = Modifier.padding(12.dp, 16.dp),
                    )
                }
                for (plugin in shown) key(plugin.id) {
                    val id = plugin.id
                    val bring = remember { BringIntoViewRequester() }
                    val placed = rows.containsKey(id)
                    LaunchedEffect(id, reveal, placed) {
                        if (reveal == id && placed) {
                            bring.bringIntoView()
                            reveal = null
                        }
                    }
                    DisposableEffect(id) { onDispose { rows.remove(id) } }
                    PluginListRow(
                        front, plugin, artwork[id], selected == id,
                        Modifier.bringIntoViewRequester(bring).onGloballyPositioned { rows[id] = it.boundsInWindow() }
                            .alpha(if (dragged == id) 0.3f else 1f)
                            .pointerInput(id) {
                                awaitEachGesture {
                                    val down = awaitFirstDown(requireUnconsumed = false)
                                    val hold = awaitLongPressOrCancellation(down.id) ?: return@awaitEachGesture
                                    grab = hold.position
                                    dragAt = (rows[id]?.topLeft ?: Offset.Zero) + grab
                                    dragged = id
                                    try {
                                        while (true) {
                                            val change = awaitPointerEvent(PointerEventPass.Initial).changes.firstOrNull { it.id == hold.id } ?: break
                                            if (change.isConsumed) break
                                            dragAt += change.positionChangeIgnoreConsumed()
                                            change.consume()
                                            if (!change.pressed) {
                                                dropNow(id)
                                                break
                                            }
                                        }
                                    } finally {
                                        dragged = null
                                    }
                                }
                            },
                    ) {
                        keyboard?.hide()
                        state.selected = id
                        state.details = true
                    }
                }
            }
            dragged?.let { id ->
                val plugin = shown.firstOrNull { it.id == id } ?: return@let
                val at = dragAt - grab - listBounds.topLeft
                PluginListRow(
                    front, plugin, artwork[id], true,
                    Modifier.offset { IntOffset(at.x.roundToInt(), at.y.roundToInt()) },
                )
            }
        }
    }
}

@Composable
private fun PluginSearch(query: String, onChange: (String) -> Unit) {
    val focus = LocalFocusManager.current
    var focused by remember { mutableStateOf(false) }
    val shape = RoundedCornerShape(6.dp)
    BasicTextField(
        value = query,
        onValueChange = onChange,
        modifier = Modifier.fillMaxWidth().padding(horizontal = 4.dp, vertical = 6.dp)
            .onFocusChanged { focused = it.hasFocus }.semantics { contentDescription = "Search Installed Plugins" },
        singleLine = true,
        textStyle = TextStyle(color = TITLE, fontSize = 14.sp),
        cursorBrush = SolidColor(ACCENT),
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
        keyboardActions = androidx.compose.foundation.text.KeyboardActions(onSearch = { focus.clearFocus() }),
        decorationBox = { field ->
            Row(
                Modifier.fillMaxWidth().heightIn(min = 48.dp).clip(shape).background(PluginField)
                    .border(1.dp, if (focused) ACCENT else PluginBorder, shape).padding(start = 11.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Canvas(Modifier.size(16.dp)) {
                    val point = Offset(size.width * 0.43f, size.height * 0.43f)
                    drawCircle(PluginSecondary, size.width * 0.28f, point, style = androidx.compose.ui.graphics.drawscope.Stroke(1.4.dp.toPx()))
                    drawLine(PluginSecondary, point + Offset(size.width * 0.21f, size.width * 0.21f),
                        Offset(size.width * 0.93f, size.height * 0.93f), 1.4.dp.toPx())
                }
                Box(Modifier.weight(1f).padding(start = 7.dp)) {
                    if (query.isEmpty()) Text("Search Installed Plugins", color = PluginSecondary, fontSize = 14.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    field()
                }
                if (query.isNotEmpty()) {
                    Box(
                        Modifier.size(48.dp).semantics { contentDescription = "Clear Search" }
                            .clickable(role = Role.Button) { onChange("") },
                        contentAlignment = Alignment.Center,
                    ) {
                        Canvas(Modifier.size(14.dp)) {
                            drawLine(PluginSecondary, Offset.Zero, Offset(size.width, size.height), 1.4.dp.toPx())
                            drawLine(PluginSecondary, Offset(size.width, 0f), Offset(0f, size.height), 1.4.dp.toPx())
                        }
                    }
                } else Spacer(Modifier.width(9.dp))
            }
        },
    )
}

@Composable
private fun PluginListRow(
    front: StoreFront,
    plugin: PluginInfo,
    item: StoreItem?,
    selected: Boolean,
    modifier: Modifier,
    onSelect: (() -> Unit)? = null,
) {
    var focused by remember { mutableStateOf(false) }
    val shape = RoundedCornerShape(6.dp)
    val choose = if (onSelect == null) Modifier else Modifier.onFocusChanged { focused = it.isFocused }
        .selectable(selected, role = Role.Button, onClick = onSelect)
    Row(
        modifier.fillMaxWidth().padding(vertical = 2.dp).heightIn(min = 48.dp).clip(shape)
            .background(if (focused) Color(if (Pc.light) 0xFF0067CD else 0xFF096BCC) else if (selected) PluginSelection else Color.Transparent)
            .then(choose).padding(horizontal = 8.dp, vertical = 5.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        PluginArtwork(front, item, 30.dp, 6.dp)
        Column(Modifier.weight(1f)) {
            Text(plugin.name, color = if (focused) Color.White else TITLE, fontSize = 14.sp, fontWeight = FontWeight.Medium,
                maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text(if (plugin.problem != null) "Unavailable" else if (plugin.on) "On" else "Off",
                color = if (focused) Color.White else PluginSecondary, fontSize = 12.sp)
        }
    }
}

@Composable
private fun PluginInspector(vm: CanvasViewModel, front: StoreFront, plugin: PluginInfo, item: StoreItem?, onRemove: () -> Unit) {
    val blocked = vm.pluginsRestricted && remember(plugin, vm.pluginsRestricted) { vm.plugins.blockedByRestrictedMode(plugin.id) }
    Column(Modifier.fillMaxSize().padding(horizontal = 20.dp)) {
        Column(
            Modifier.weight(1f).kineticVerticalScroll(rememberScrollState()).padding(top = 16.dp, bottom = 10.dp),
        ) {
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                PluginArtwork(front, item, 52.dp, 10.dp)
                Column(Modifier.weight(1f)) {
                    Text(plugin.name, color = TITLE, fontSize = 23.sp, fontWeight = FontWeight.SemiBold)
                    val byline = listOf(plugin.publisher.takeIf { it.isNotBlank() }, "Version ${plugin.version}").filterNotNull().joinToString(" / ")
                    Text(byline, color = PluginSecondary, fontSize = 13.sp)
                }
                Row(
                    Modifier.heightIn(min = 48.dp).toggleable(plugin.on, enabled = !blocked, role = Role.Switch) { vm.setPluginOn(plugin, it) },
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Text(if (blocked) "Blocked" else "Enabled", color = PluginSecondary, fontSize = 14.sp)
                    Switch(plugin.on, !blocked)
                }
            }
            if (plugin.description.isNotBlank()) {
                Text(plugin.description, color = PluginSecondary, fontSize = 14.sp, modifier = Modifier.padding(top = 10.dp))
            }
            plugin.problem?.let {
                Text(it, color = PluginWarning, fontSize = 13.sp,
                    modifier = Modifier.padding(top = 8.dp).fillMaxWidth().clip(RoundedCornerShape(6.dp))
                        .background(PluginWarning.copy(alpha = 0.12f)).padding(12.dp))
            }
            Text("Settings", color = TITLE, fontSize = 16.sp, fontWeight = FontWeight.SemiBold,
                modifier = Modifier.padding(top = 16.dp, bottom = 8.dp).semantics { heading() })
            PluginSettings(vm, plugin)
        }
        if (plugin.source == PluginSource.FILE) {
            PluginDivider()
            Box(Modifier.fillMaxWidth().padding(vertical = 5.dp), contentAlignment = Alignment.CenterEnd) {
                PluginButton("Remove Plugin...", destructive = true, onClick = onRemove)
            }
        }
    }
}

@Composable
private fun PluginSettings(vm: CanvasViewModel, plugin: PluginInfo) {
    val empty = when {
        plugin.problem != null -> "Settings are unavailable."
        !plugin.on -> "Enable this plugin to use its settings."
        plugin.controls.isEmpty() && plugin.features.isEmpty() && plugin.actions.isEmpty() -> "This plugin has no settings."
        else -> null
    }
    if (empty != null) {
        PluginGroup { Text(empty, color = PluginSecondary, fontSize = 14.sp, modifier = Modifier.padding(14.dp)) }
        return
    }
    fun run(action: String) {
        StoreSheet.hide()
        vm.runPluginAction(action)
    }
    if (plugin.features.isEmpty()) {
        PluginGroup {
            plugin.controls.forEachIndexed { index, control ->
                if (index > 0) PluginDivider()
                PluginControlRow(control, vm)
            }
            plugin.actions.forEachIndexed { index, action ->
                if (index > 0 || plugin.controls.isNotEmpty()) PluginDivider()
                PluginButton(action.label, modifier = Modifier.padding(horizontal = 14.dp)) { run(action.key) }
            }
        }
        return
    }
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        if (plugin.top.isNotEmpty()) PluginGroup {
            plugin.top.forEachIndexed { index, control ->
                if (index > 0) PluginDivider()
                PluginControlRow(control, vm)
            }
        }
        for (feature in plugin.features) key(feature.control.key) {
            val control = feature.control
            PluginGroup {
                Row(
                    Modifier.fillMaxWidth().heightIn(min = 48.dp).toggleable(control.on, role = Role.Switch) { vm.setPluginSwitch(control.key, it) }
                        .padding(horizontal = 14.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                        Text(control.label, color = TITLE, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
                        if (feature.description.isNotBlank()) Text(feature.description, color = PluginSecondary, fontSize = 13.sp)
                    }
                    Switch(control.on, true)
                }
                if (control.on) {
                    feature.controls.forEach {
                        PluginDivider()
                        PluginControlRow(it, vm)
                    }
                    feature.actions.forEach {
                        PluginDivider()
                        PluginButton(it.label, modifier = Modifier.padding(horizontal = 14.dp)) { run(it.key) }
                    }
                }
            }
        }
    }
}

@Composable
private fun PluginGroup(content: @Composable ColumnScope.() -> Unit) {
    val shape = RoundedCornerShape(8.dp)
    Column(Modifier.fillMaxWidth().clip(shape).background(GROUP_FILL).border(1.dp, SEP, shape), content = content)
}

@Composable
private fun PluginDivider() {
    Box(Modifier.fillMaxWidth().height(1.dp).background(SEP))
}

@Composable
private fun PluginButton(label: String, modifier: Modifier = Modifier, destructive: Boolean = false, onClick: () -> Unit) {
    var focused by remember { mutableStateOf(false) }
    val shape = RoundedCornerShape(6.dp)
    Box(
        modifier.heightIn(min = 48.dp).onFocusChanged { focused = it.isFocused }.clickable(role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Box(
            Modifier.clip(shape).background(PluginField).border(if (focused) 2.dp else 1.dp, if (focused) ACCENT else PluginBorder, shape)
                .heightIn(min = 32.dp).padding(horizontal = 12.dp, vertical = 5.dp),
            contentAlignment = Alignment.Center,
        ) {
            Text(label, color = if (destructive) PluginRed else TITLE, fontSize = 14.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
    }
}

@Composable
internal fun PluginConfirmation(
    title: String, message: String, action: String,
    onCancel: () -> Unit, onConfirm: () -> Unit, destructive: Boolean = false,
) {
    Dialog(onDismissRequest = onCancel, properties = DialogProperties(dismissOnClickOutside = false, usePlatformDefaultWidth = false)) {
        val shape = RoundedCornerShape(14.dp)
        Column(
            Modifier.padding(20.dp).widthIn(max = 422.dp).fillMaxWidth().clip(shape).background(BG)
                .border(1.dp, SEP, shape).padding(horizontal = 20.dp, vertical = 16.dp),
        ) {
            Text(title, color = TITLE, fontSize = 17.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.semantics { heading() })
            Text(message, color = PluginSecondary, fontSize = 14.sp,
                modifier = Modifier.padding(top = 9.dp, bottom = 6.dp).heightIn(max = 280.dp).kineticVerticalScroll(rememberScrollState()))
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp, Alignment.End)) {
                PluginButton("Cancel", onClick = onCancel)
                PluginButton(action, destructive = destructive, onClick = onConfirm)
            }
        }
    }
}

@Composable
private fun PluginArtwork(front: StoreFront, item: StoreItem?, edge: Dp, radius: Dp) {
    val bitmap = if (item == null) null else artworkBitmap(item, front, square = true)
    val pixels = with(LocalDensity.current) { edge.roundToPx() }
    val reduced by produceState<Bitmap?>(null, bitmap, pixels) {
        value = bitmap?.let { image ->
            withContext(Dispatchers.Default) {
                var sample = image
                // Halving before the final draw keeps fine marks from breaking up in small rows.
                while (minOf(sample.width, sample.height) > pixels * 2) {
                    sample = Bitmap.createScaledBitmap(sample, sample.width / 2, sample.height / 2, true)
                }
                sample
            }
        }
    }
    val sampled = reduced
    if (sampled == null) {
        Box(Modifier.size(edge).background(TILE_FILL, RoundedCornerShape(radius)), contentAlignment = Alignment.Center) {
            Icon(PcIcons.Actions, contentDescription = null, tint = PluginSecondary, modifier = Modifier.size(edge * 0.55f))
        }
    } else {
        val paint = remember(sampled) {
            Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG).apply {
                shader = BitmapShader(sampled, Shader.TileMode.CLAMP, Shader.TileMode.CLAMP)
            }
        }
        val matrix = remember { Matrix() }
        val background = TILE_FILL
        Canvas(Modifier.size(edge)) {
            val corner = radius.toPx()
            drawRoundRect(background, cornerRadius = CornerRadius(corner))
            val scale = minOf(size.width / sampled.width, size.height / sampled.height)
            val width = sampled.width * scale
            val height = sampled.height * scale
            val left = (size.width - width) / 2f
            val top = (size.height - height) / 2f
            matrix.setScale(scale, scale)
            matrix.postTranslate(left, top)
            paint.shader?.setLocalMatrix(matrix)
            drawContext.canvas.nativeCanvas.drawRoundRect(left, top, left + width, top + height, corner, corner, paint)
        }
    }
}
