package dev.harrison.panellibgpui

//? if >=26.3 {
/*import com.mojang.blaze3d.systems.RenderSystem
import com.mojang.renderpearl.api.GpuFormat
import com.mojang.renderpearl.api.pipeline.BlendFunction
import com.mojang.renderpearl.api.pipeline.ColorTargetState
import com.mojang.renderpearl.api.pipeline.PrimitiveTopology
import com.mojang.renderpearl.api.pipeline.RenderPipeline
import com.mojang.renderpearl.api.textures.FilterMode
import com.mojang.renderpearl.api.textures.GpuTexture
import com.mojang.renderpearl.api.textures.GpuTextureView
import dev.harrison.panellibgpui.bridge.Native
import net.minecraft.client.Minecraft
import net.minecraft.client.Screenshot
import net.minecraft.client.renderer.BindGroupLayouts
import net.minecraft.client.renderer.RenderPipelines
import net.minecraft.resources.Identifier
import org.lwjgl.sdl.SDLError
import org.lwjgl.sdl.SDLVideo
import org.lwjgl.system.MemoryUtil
import java.io.File
import java.nio.ByteBuffer
import java.util.Optional

// The overlay when Minecraft does not render with OpenGL (26.3's Vulkan backend). gpui keeps its OpenGL renderer: it
// draws into a framebuffer of a hidden OpenGL context of our own (an SDL window), the pixels are read back, uploaded
// to a texture through Minecraft's renderer API and blended onto the main render target right before Minecraft blits
// that to the window (FrameMixin). Costs one read-back and one upload per frame while the overlay is visible.
internal object OffscreenOverlay {
    @JvmStatic val active: Boolean by lazy { backend() != "OpenGL" }

    private fun backend() = RenderSystem.getDevice().deviceInfo.backendName()

    private var window = 0L

    // SDL delivers our hidden window's events (e.g. its size) through the same queue as Minecraft's, and
    // Minecraft's Window does not check which window an event is for (WindowEventMixin drops ours).
    @JvmStatic fun isOwnWindow(handle: Long) = handle != 0L && handle == window
    private var context = 0L
    private var broken = false
    private var pixels: ByteBuffer? = null
    private var texture: GpuTexture? = null
    private var view: GpuTextureView? = null

    // A full-screen triangle sampling our texture, blended with premultiplied alpha (what gpui's renderer writes).
    private val pipeline: RenderPipeline by lazy {
        RenderPipeline.builder(RenderPipelines.GLOBALS_SNIPPET)
            .withLocation(Identifier.fromNamespaceAndPath("panellib_gpui", "pipeline/overlay_composite"))
            .withVertexShader("core/screenquad")
            .withFragmentShader("core/blit_screen")
            .withBindGroupLayout(BindGroupLayouts.IN_SAMPLER)
            .withColorTargetState(ColorTargetState(Optional.of(BlendFunction.TRANSLUCENT_PREMULTIPLIED_ALPHA), GpuFormat.RGBA8_UNORM, 15))
            .withPrimitiveTopology(PrimitiveTopology.TRIANGLES)
            .build()
    }

    private fun makeCurrent(): Boolean {
        if (context != 0L) return SDLVideo.SDL_GL_MakeCurrent(window, context)
        if (broken) return false
        SDLVideo.SDL_GL_SetAttribute(SDLVideo.SDL_GL_CONTEXT_MAJOR_VERSION, 3)
        SDLVideo.SDL_GL_SetAttribute(SDLVideo.SDL_GL_CONTEXT_MINOR_VERSION, 3)
        SDLVideo.SDL_GL_SetAttribute(SDLVideo.SDL_GL_CONTEXT_PROFILE_MASK, SDLVideo.SDL_GL_CONTEXT_PROFILE_CORE)
        SDLVideo.SDL_GL_SetAttribute(SDLVideo.SDL_GL_CONTEXT_FLAGS, SDLVideo.SDL_GL_CONTEXT_FORWARD_COMPATIBLE_FLAG)
        window = SDLVideo.SDL_CreateWindow("panel-lib-gpui", 16, 16, SDLVideo.SDL_WINDOW_OPENGL or SDLVideo.SDL_WINDOW_HIDDEN)
        if (window != 0L) context = SDLVideo.SDL_GL_CreateContext(window)
        if (context == 0L || !SDLVideo.SDL_GL_MakeCurrent(window, context)) {
            broken = true
            PanelLibGpui.LOG.error("no OpenGL context for the overlay (Minecraft renders with {}): {}", backend(), SDLError.SDL_GetError())
            return false
        }
        PanelLibGpui.LOG.info("overlay renders offscreen and is composited (Minecraft renders with {})", backend())
        return true
    }

    // Draws the overlay over Minecraft's main render target; called right before the swapchain blit.
    @JvmStatic fun frame(logicalWidth: Int, logicalHeight: Int): Boolean {
        val target = Minecraft.getInstance().gameRenderer.mainRenderTarget()
        val targetView = target.colorTextureView ?: return false
        val pw = target.width
        val ph = target.height
        if (pw <= 0 || ph <= 0 || !makeCurrent()) return false
        // Every frame: a hot-reloaded native library starts without it.
        Native.setGlProcAddress(SDLVideo.Functions.GL_GetProcAddress)
        val need = pw * ph * 4
        val buf = pixels?.takeIf { it.capacity() >= need } ?: run {
            pixels?.let(MemoryUtil::memFree)
            MemoryUtil.memAlloc(need).also { pixels = it }
        }
        buf.clear()
        if (!Native.frameOffscreen(logicalWidth.toFloat(), logicalHeight.toFloat(), pw.toFloat() / logicalWidth, pw, ph, buf)) return false
        buf.limit(need)

        val device = RenderSystem.getDevice()
        var tex = texture
        if (tex == null || tex.getWidth(0) != pw || tex.getHeight(0) != ph) {
            view?.close()
            tex?.close()
            tex = device.createTexture("panel-lib-gpui overlay", GpuTexture.USAGE_COPY_DST or GpuTexture.USAGE_TEXTURE_BINDING, GpuFormat.RGBA8_UNORM, pw, ph, 1, 1)
            texture = tex
            view = device.createTextureView(tex)
        }
        val encoder = device.createCommandEncoder()
        encoder.writeToTexture(tex, buf, 0, 0, 0, 0, pw, ph)
        encoder.createRenderPass({ "panel-lib-gpui overlay" }, targetView, Optional.empty()).use { pass ->
            pass.setPipeline(RenderSystem.getCompiledPipeline(pipeline))
            RenderSystem.bindDefaultUniforms(pass)
            pass.setUniform("InSampler", view!!, RenderSystem.getSamplerCache().getClampToEdge(FilterMode.NEAREST))
            pass.draw(3, 1, 0, 0)
        }
        DevDriver.takePendingShot()?.let { path ->
            Screenshot.takeScreenshot(target) { img ->
                img.use { it.writeToFile(File(path)) }
                PanelLibGpui.LOG.info("[driver] shot {} ({}x{})", path, pw, ph)
            }
        }
        return true
    }
}
*///?}
