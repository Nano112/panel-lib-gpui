package dev.harrison.panellibgpui

import net.minecraft.client.KeyboardHandler
import net.minecraft.client.Minecraft
import net.minecraft.client.MouseHandler
//? if >=1.21.9 {
import net.minecraft.client.input.CharacterEvent
import net.minecraft.client.input.KeyEvent
import net.minecraft.client.input.MouseButtonInfo
//?}
import org.lwjgl.opengl.GL11
import org.lwjgl.opengl.GL30
import java.awt.image.BufferedImage
import java.io.File
import java.io.RandomAccessFile
import java.nio.ByteBuffer
import java.nio.ByteOrder
import javax.imageio.ImageIO

/**
 * Dev-only test driver for Minecraft versions MC-Inspector does not cover. Off unless the JVM is started with
 * -Dpanellib.gpui.driver=<file> (the dev run sets it with -PgpuiDriver=<file>). Each frame it runs the lines appended
 * to that file since the previous frame:
 *
 *     key <glfw key code>      press and release a key
 *     text <string>            type text
 *     click <x> <y>            move the mouse there and left-click (window coordinates, logical px)
 *     overlay                  toggle the overlay
 *     open <panel id>          open a panel
 *     shot <file.png>          save the presented frame, overlay included
 *     state                    log overlay and demo state as JSON ([driver] state: {...}) for scripted checks
 *
 * Input goes through Minecraft's own KeyboardHandler and MouseHandler methods, so the input mixins and the per-version
 * translation (SDL scancodes and buttons on 26.3) run exactly as for real input. Results go to the log as [driver].
 */
internal object DevDriver {
    private val file: File? = System.getProperty("panellib.gpui.driver")?.let(::File)
    private var offset = 0L
    private var pendingShot: String? = null
    private val mc get() = Minecraft.getInstance()

    /** Start of Overlay.render: run new commands. */
    fun poll() {
        val f = file ?: return
        if (!f.exists() || f.length() <= offset) return
        val text = RandomAccessFile(f, "r").use { raf ->
            raf.seek(offset)
            ByteArray((raf.length() - offset).toInt()).also { raf.readFully(it) }
        }
        val end = text.lastIndexOf('\n'.code.toByte())
        if (end < 0) return
        offset += end + 1
        String(text, 0, end + 1).lines().map { it.trim() }.filter { it.isNotEmpty() }.forEach { line ->
            try {
                run(line)
                PanelLibGpui.LOG.info("[driver] ok: {}", line)
            } catch (t: Throwable) {
                PanelLibGpui.LOG.error("[driver] failed: {}", line, t)
            }
        }
    }

    /** A requested screenshot path, for renderers that capture frames themselves (OffscreenOverlay). */
    fun takePendingShot(): String? = pendingShot.also { pendingShot = null }

    /** After the overlay drew into the default framebuffer: save a requested screenshot. */
    fun afterFrame(width: Int, height: Int) {
        val path = pendingShot ?: return
        pendingShot = null
        val buf = ByteBuffer.allocateDirect(width * height * 4).order(ByteOrder.nativeOrder())
        GL30.glBindFramebuffer(GL30.GL_READ_FRAMEBUFFER, 0)
        GL11.glPixelStorei(GL11.GL_PACK_ALIGNMENT, 1)
        GL11.glReadPixels(0, 0, width, height, GL11.GL_RGBA, GL11.GL_UNSIGNED_BYTE, buf)
        val img = BufferedImage(width, height, BufferedImage.TYPE_INT_RGB)
        for (y in 0 until height) for (x in 0 until width) {
            val i = ((height - 1 - y) * width + x) * 4
            val r = buf.get(i).toInt() and 0xff
            val g = buf.get(i + 1).toInt() and 0xff
            val b = buf.get(i + 2).toInt() and 0xff
            img.setRGB(x, y, (r shl 16) or (g shl 8) or b)
        }
        ImageIO.write(img, "png", File(path))
        PanelLibGpui.LOG.info("[driver] shot {} ({}x{})", path, width, height)
    }

    private fun run(line: String) {
        val cmd = line.substringBefore(' ')
        val arg = line.substringAfter(' ', "")
        when (cmd) {
            "key" -> { key(arg.trim().toInt(), Compat.PRESS); key(arg.trim().toInt(), Compat.RELEASE) }
            "text" -> arg.codePoints().forEach(::char)
            "click" -> {
                val (x, y) = arg.trim().split(Regex("\\s+")).map { it.toDouble() }
                move(x, y); button(0, Compat.PRESS); button(0, Compat.RELEASE)
            }
            "overlay" -> Overlay.toggle()
            "open" -> (PanelLibGpui.api().panel(arg.trim()) ?: error("no panel")).open()
            "shot" -> pendingShot = arg.trim()
            "screen" -> describeScreen()
            "button" -> clickButton(arg.trim())
            "state" -> PanelLibGpui.LOG.info("[driver] state: {}", stateJson())
            else -> error("unknown command")
        }
    }

    /** Logs the open vanilla screen and its buttons with their centers in window coordinates. */
    private fun describeScreen() {
        val screen = Compat.screen()
        if (screen == null) { PanelLibGpui.LOG.info("[driver] screen: none"); return }
        val gui = mc.window.guiScale
        val widgets = screen.children().filterIsInstance<net.minecraft.client.gui.components.AbstractWidget>()
            .joinToString("; ") { w -> "'${w.message.string}' @ ${((w.x + w.width / 2) * gui).toInt()},${((w.y + w.height / 2) * gui).toInt()}" }
        PanelLibGpui.LOG.info("[driver] screen: {} [{}]", screen.javaClass.name, widgets)
    }

    private fun stateJson(): String {
        val d = dev.harrison.panellibgpui.demo.DemoState
        return "{\"fps\":" + mc.fps + ",\"renderer\":" + Json.write(Compat.rendererName()) +
            ",\"overlay\":" + PanelLibGpui.debugState() + ",\"demo\":{\"counter\":" + d.counter +
            ",\"name\":" + Json.write(d.name) + ",\"submitted\":" + Json.write(d.submitted) + "}}"
    }

    /** Clicks the first button on the open screen whose label contains [label]. */
    private fun clickButton(label: String) {
        val screen = Compat.screen() ?: error("no screen")
        val gui = mc.window.guiScale
        val w = screen.children().filterIsInstance<net.minecraft.client.gui.components.AbstractWidget>()
            .firstOrNull { it.message.string.contains(label, ignoreCase = true) } ?: error("no button '$label'")
        // A synthetic click can be dropped while the window is unfocused, so press the button directly.
        generateSequence<Class<*>>(w.javaClass) { it.superclass }.flatMap { it.declaredMethods.asSequence() }
            .first { it.name == "onPress" }
            .apply { isAccessible = true }
            .let { m -> m.invoke(w, *arrayOfNulls<Any>(m.parameterCount)) }
    }

    private fun method(owner: Class<*>, name: String, vararg types: Class<*>) =
        owner.getDeclaredMethod(name, *types).apply { isAccessible = true }

    private val J = java.lang.Long.TYPE
    private val I = Integer.TYPE
    private val D = java.lang.Double.TYPE

    /** glfwKey and action in GLFW numbering; converted to this version's numbering like real input would be. */
    private fun key(glfwKey: Int, action: Int) {
        val code = Compat.nativeKey(glfwKey)
        //? if >=1.21.9 {
        method(KeyboardHandler::class.java, "keyPress", J, I, KeyEvent::class.java)
            .invoke(mc.keyboardHandler, Compat.windowHandle(), action, KeyEvent(code, 0, 0))
        //?} else {
        /*method(KeyboardHandler::class.java, "keyPress", J, I, I, I, I)
            .invoke(mc.keyboardHandler, Compat.windowHandle(), code, 0, action, 0)
        *///?}
    }

    private fun char(codepoint: Int) {
        //? if >=1.21.9 {
        val ctor = CharacterEvent::class.java.constructors.first()
        val event = ctor.newInstance(*Array<Any>(ctor.parameterCount) { if (it == 0) codepoint else 0 })
        method(KeyboardHandler::class.java, "charTyped", J, CharacterEvent::class.java)
            .invoke(mc.keyboardHandler, Compat.windowHandle(), event)
        //?} else {
        /*method(KeyboardHandler::class.java, "charTyped", J, I, I).invoke(mc.keyboardHandler, Compat.windowHandle(), codepoint, 0)
        *///?}
    }

    private fun move(x: Double, y: Double) {
        //? if >=26.3 {
        /*method(MouseHandler::class.java, "onMove", J, D, D, D, D).invoke(mc.mouseHandler, Compat.windowHandle(), x, y, 0.0, 0.0)
        *///?} else {
        method(MouseHandler::class.java, "onMove", J, D, D).invoke(mc.mouseHandler, Compat.windowHandle(), x, y)
        //?}
    }

    /** button in GLFW numbering (0 left). */
    private fun button(glfwButton: Int, action: Int) {
        //? if >=26.3 {
        /*val native = when (glfwButton) { 0 -> 1; 1 -> 3; 2 -> 2; else -> glfwButton + 1 }
        *///?} else {
        val native = glfwButton
        //?}
        //? if >=1.21.9 {
        method(MouseHandler::class.java, "onButton", J, MouseButtonInfo::class.java, I)
            .invoke(mc.mouseHandler, Compat.windowHandle(), MouseButtonInfo(native, 0), action)
        //?} else {
        /*method(MouseHandler::class.java, "onPress", J, I, I, I).invoke(mc.mouseHandler, Compat.windowHandle(), native, action, 0)
        *///?}
    }
}
