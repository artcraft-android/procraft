package io.github.artcraftandroid.procraft.canvas

import org.junit.Assert.assertEquals
import org.junit.Test

class PrintSizeTest {
    @Test
    fun physicalPpiAveragesValidAxesAndFallsBackCleanly() {
        assertEquals(264f, physicalPpi(263f, 265f, 320), 1e-4f)
        assertEquals(300f, physicalPpi(300f, 0f, 320), 1e-4f)
        assertEquals(298f, physicalPpi(Float.NaN, 298f, 320), 1e-4f)
        assertEquals(320f, physicalPpi(0f, -1f, 320), 1e-4f)
        assertEquals(160f, physicalPpi(Float.POSITIVE_INFINITY, 0f, 0), 1e-4f)
    }
}
