package io.github.artcraftandroid.procraft.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.artcraftandroid.procraft.canvas.CanvasViewModel
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.hypot
import kotlin.math.min
import kotlin.math.sign

private enum class AxisLock { NONE, X, Y }

private data class GizmoAxis(
    val label: String,
    val dir: FloatArray,
    val color: Color,
    val positive: Boolean,
    val yaw: Float,
    val pitch: Float,
)

private val GIZMO_AXES = listOf(
    GizmoAxis("X", floatArrayOf(1f, 0f, 0f), Color(0xFFFF4D4F), true, (PI / 2.0).toFloat(), 0f),
    GizmoAxis("-X", floatArrayOf(-1f, 0f, 0f), Color(0xFFFF4D4F), false, (-PI / 2.0).toFloat(), 0f),
    GizmoAxis("Y", floatArrayOf(0f, 1f, 0f), Color(0xFF4CD964), true, 0f, (PI / 2.0).toFloat()),
    GizmoAxis("-Y", floatArrayOf(0f, -1f, 0f), Color(0xFF4CD964), false, 0f, (-PI / 2.0).toFloat()),
    GizmoAxis("Z", floatArrayOf(0f, 0f, 1f), Color(0xFF3B82F6), true, 0f, 0f),
    GizmoAxis("-Z", floatArrayOf(0f, 0f, -1f), Color(0xFF3B82F6), false, PI.toFloat(), 0f),
)

/** Rotate vector `v` by the conjugate of unit quaternion `q = [qx, qy, qz, qw]` (world -> camera). */
private fun worldToCamera(q: List<Float>, v: FloatArray): FloatArray {
    if (q.size < 4) return v
    val qx = -q[0]
    val qy = -q[1]
    val qz = -q[2]
    val qw = q[3]
    val vx = v[0]
    val vy = v[1]
    val vz = v[2]
    // t = 2 * cross(q.xyz, v)
    val tx = 2f * (qy * vz - qz * vy)
    val ty = 2f * (qz * vx - qx * vz)
    val tz = 2f * (qx * vy - qy * vx)
    return floatArrayOf(
        vx + qw * tx + (qy * tz - qz * ty),
        vy + qw * ty + (qz * tx - qx * tz),
        vz + qw * tz + (qx * ty - qy * tx),
    )
}

/**
 * Blender-style 3D navigation gizmo in the top-right corner of the canvas:
 * - Drag anywhere inside the sphere to orbit freely (boosted sensitivity).
 * - Tap any axis endpoint (X, Y, Z, -X, -Y, -Z) to snap straight to that view.
 * - Toggle X / Y axis lock or 15-degree Snap mode in the compact bar below.
 */
@Composable
fun OrbitGizmo(vm: CanvasViewModel, modifier: Modifier = Modifier) {
    var rotation by remember { mutableStateOf(listOf(0f, 0f, 0f, 1f)) }
    var axisLock by remember { mutableStateOf(AxisLock.NONE) }
    var snapSteps by remember { mutableStateOf(false) }

    // Keep gizmo orientation synced with the 3D camera every frame.
    LaunchedEffect(vm.session, vm.modelOpen, vm.modelFlat) {
        while (vm.modelOpen && !vm.modelFlat) {
            withFrameNanos {
                val q = vm.session?.modelRotation()
                if (q != null && q.size >= 4) rotation = q
            }
        }
    }

    val density = LocalDensity.current
    val config = LocalConfiguration.current
    val minSidePx = with(density) { min(config.screenWidthDp, config.screenHeightDp).dp.toPx() }.coerceAtLeast(1f)
    // Scale drag so a small drag inside the 92dp gizmo orbits smoothly; 15 deg step in pixels for Snap mode.
    val dragGain = (minSidePx / with(density) { 180.dp.toPx() }).coerceIn(1.5f, 4.5f)
    val snapStepPx = minSidePx * ((15.0 * PI / 180.0).toFloat() / 9.08f)
    val textMeasurer = rememberTextMeasurer()

    Column(
        modifier = modifier,
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Box(
            modifier = Modifier
                .size(92.dp)
                .clip(CircleShape)
                .background(Color(0x88141418))
                .border(1.dp, Color(0x33FFFFFF), CircleShape)
                .pointerInput(dragGain, snapStepPx) {
                    val tapSlop = 8f * density.density
                    awaitEachGesture {
                        val down = awaitFirstDown()
                        down.consume()
                        var prev = down.position
                        var moved = 0f
                        var accX = 0f
                        var accY = 0f
                        var dragged = false
                        while (true) {
                            val event = awaitPointerEvent()
                            val c = event.changes.firstOrNull { it.id == down.id } ?: break
                            if (!c.pressed) {
                                c.consume()
                                if (!dragged) {
                                    // Tap: check if user tapped near one of the 6 axis endpoints (front-most wins).
                                    val center = Offset(size.width / 2f, size.height / 2f)
                                    val radius = size.width * 0.34f
                                    val hitR = 15f * density.density
                                    val hit = GIZMO_AXES
                                        .map { axis ->
                                            val cam = worldToCamera(rotation, axis.dir)
                                            val pt = Offset(center.x + cam[0] * radius, center.y - cam[1] * radius)
                                            Triple(axis, pt, cam[2])
                                        }
                                        .sortedByDescending { it.third }
                                        .firstOrNull { (_, pt, _) ->
                                            hypot(c.position.x - pt.x, c.position.y - pt.y) <= hitR
                                        }
                                    hit?.first?.let { axis ->
                                        vm.session?.snapModelView(axis.yaw, axis.pitch)
                                    }
                                }
                                break
                            }
                            val dxRaw = c.position.x - prev.x
                            val dyRaw = c.position.y - prev.y
                            prev = c.position
                            moved += hypot(dxRaw, dyRaw)
                            if (moved > tapSlop) dragged = true
                            if (dragged) {
                                val dx = if (axisLock == AxisLock.X) 0f else dxRaw * dragGain
                                val dy = if (axisLock == AxisLock.Y) 0f else dyRaw * dragGain
                                if (snapSteps) {
                                    accX += dx
                                    accY += dy
                                    val sx = if (abs(accX) >= snapStepPx) sign(accX) * snapStepPx else 0f
                                    val sy = if (abs(accY) >= snapStepPx) sign(accY) * snapStepPx else 0f
                                    if (sx != 0f || sy != 0f) {
                                        accX -= sx
                                        accY -= sy
                                        vm.session?.turnModel(sx, sy)
                                    }
                                } else if (dx != 0f || dy != 0f) {
                                    vm.session?.turnModel(dx, dy)
                                }
                            }
                            c.consume()
                        }
                    }
                },
        ) {
            Canvas(modifier = Modifier.matchParentSize()) {
                val center = Offset(size.width / 2f, size.height / 2f)
                val radius = size.width * 0.34f
                val projected = GIZMO_AXES
                    .map { axis ->
                        val cam = worldToCamera(rotation, axis.dir)
                        Triple(axis, Offset(center.x + cam[0] * radius, center.y - cam[1] * radius), cam[2])
                    }
                    .sortedBy { it.third } // draw back-to-front

                for ((axis, pt, depth) in projected) {
                    val alpha = if (depth >= 0f) 1f else 0.42f
                    if (axis.positive) {
                        drawLine(
                            color = axis.color.copy(alpha = alpha * 0.9f),
                            start = center,
                            end = pt,
                            strokeWidth = 2.2.dp.toPx(),
                            cap = StrokeCap.Round,
                        )
                        val dotR = 9.5.dp.toPx()
                        drawCircle(color = axis.color.copy(alpha = alpha), radius = dotR, center = pt)
                        val measured = textMeasurer.measure(
                            axis.label,
                            style = TextStyle(color = Color.White, fontSize = 9.sp, fontWeight = FontWeight.Bold),
                        )
                        drawText(
                            measured,
                            topLeft = Offset(pt.x - measured.size.width / 2f, pt.y - measured.size.height / 2f),
                        )
                    } else {
                        val dotR = 6.5.dp.toPx()
                        drawCircle(color = Color(0xCC1E1E24), radius = dotR, center = pt)
                        drawCircle(
                            color = axis.color.copy(alpha = alpha),
                            radius = dotR,
                            center = pt,
                            style = Stroke(width = 1.6.dp.toPx()),
                        )
                    }
                }
            }
        }

        // Compact axis-lock & snap controls: X | Y | Snap
        Row(
            modifier = Modifier
                .clip(RoundedCornerShape(10.dp))
                .background(Color(0x99141418))
                .border(1.dp, Color(0x28FFFFFF), RoundedCornerShape(10.dp))
                .padding(horizontal = 4.dp, vertical = 3.dp),
            horizontalArrangement = Arrangement.spacedBy(3.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            GizmoChip("X", axisLock == AxisLock.X, Color(0xFFFF4D4F)) {
                axisLock = if (axisLock == AxisLock.X) AxisLock.NONE else AxisLock.X
            }
            GizmoChip("Y", axisLock == AxisLock.Y, Color(0xFF4CD964)) {
                axisLock = if (axisLock == AxisLock.Y) AxisLock.NONE else AxisLock.Y
            }
            GizmoChip("Snap", snapSteps, Pc.Accent) {
                snapSteps = !snapSteps
            }
        }
    }
}

@Composable
private fun GizmoChip(label: String, active: Boolean, activeColor: Color, onClick: () -> Unit) {
    Box(
        modifier = Modifier
            .clip(RoundedCornerShape(7.dp))
            .background(if (active) activeColor.copy(alpha = 0.28f) else Color.Transparent)
            .border(1.dp, if (active) activeColor else Color.Transparent, RoundedCornerShape(7.dp))
            .clickable(onClick = onClick)
            .padding(horizontal = 6.dp, vertical = 2.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = label,
            color = if (active) Color.White else Color(0xCCFFFFFF),
            fontSize = 10.sp,
            fontWeight = if (active) FontWeight.Bold else FontWeight.Medium,
        )
    }
}
