package dev.harrison.panellibgpui.bridge;

import java.io.InputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;

/**
 * JNI surface of the Rust panel_host library. Every method must be called on Minecraft's render thread
 * (the thread that owns the GL context). The host initialises lazily inside the first {@link #frame}.
 */
public final class Native {
    private static volatile boolean loaded;
    private static volatile String loadError;

    private Native() {}

    private static int generation;

    /** Dev builds: the cargo output this JVM loads (and hot-reloads) instead of the copy inside the jar. */
    public static final String DEV_NATIVE = System.getProperty("panellib.gpui.devNative");

    public static boolean isLoaded() { return loaded; }
    public static String loadError() { return loadError; }

    public static synchronized void load() {
        if (loaded || loadError != null) return;
        try {
            if (DEV_NATIVE != null && Files.isRegularFile(Path.of(DEV_NATIVE))) {
                loadCopy(Path.of(DEV_NATIVE));
                loaded = true;
                return;
            }
            String os = System.getProperty("os.name").toLowerCase();
            String arch = System.getProperty("os.arch");
            arch = (arch.equals("aarch64") || arch.equals("arm64")) ? "aarch64" : "x86_64";
            String tag; String lib;
            if (os.contains("mac")) { tag = "macos"; lib = "libpanel_host.dylib"; }
            else if (os.contains("win")) { tag = "windows"; lib = "panel_host.dll"; }
            else { tag = "linux"; lib = "libpanel_host.so"; }
            String res = "/natives/" + tag + "-" + arch + "/" + lib;
            try (InputStream in = Native.class.getResourceAsStream(res)) {
                if (in == null) throw new IllegalStateException("native library missing from jar: " + res);
                Path dir = Files.createTempDirectory("panellib-gpui");
                Path file = dir.resolve(lib);
                Files.copy(in, file, StandardCopyOption.REPLACE_EXISTING);
                file.toFile().deleteOnExit();
                dir.toFile().deleteOnExit();
                System.load(file.toAbsolutePath().toString());
            }
            loaded = true;
        } catch (Throwable t) {
            loadError = t.toString();
        }
    }

    /**
     * Loads a private copy of a native library. Each copy gets a unique path so the OS maps a fresh image;
     * its JNI_OnLoad re-binds every native method below to the new code. The old image stays mapped (never
     * unloaded) because gpui may still hold pointers into it; its host must be shut down first.
     */
    public static synchronized void loadCopy(Path src) throws java.io.IOException {
        String name = src.getFileName().toString();
        int dot = name.lastIndexOf('.');
        Path dir = Files.createTempDirectory("panellib-gpui-dev");
        Path file = dir.resolve(name.substring(0, dot) + "-" + (++generation) + name.substring(dot));
        Files.copy(src, file, StandardCopyOption.REPLACE_EXISTING);
        file.toFile().deleteOnExit();
        dir.toFile().deleteOnExit();
        System.load(file.toAbsolutePath().toString());
    }

    /** Pump gpui and draw the overlay into the currently bound framebuffer. False if the host failed. */
    public static native boolean frame(float logicalWidth, float logicalHeight, float scale);
    /**
     * Like {@link #frame} but into the native side's own framebuffer of pw x ph device pixels, read back into
     * {@code out} (direct, at least pw * ph * 4 bytes): RGBA8, premultiplied alpha, bottom row first. For renderers
     * without an OpenGL default framebuffer; an OpenGL context of the caller's must be current.
     */
    public static native boolean frameOffscreen(float logicalWidth, float logicalHeight, float scale, int pw, int ph, java.nio.ByteBuffer out);
    /** GetProcAddress of the caller's GL context (e.g. SDL_GL_GetProcAddress); call before the first frame. */
    public static native void setGlProcAddress(long getProcAddress);
    public static native void setTree(String json);
    public static native String pollEvents();
    public static native void mouseMove(float x, float y);
    public static native boolean mouseButton(int button, boolean pressed, int mods);
    public static native boolean scroll(float dx, float dy);
    /** action: 0 release, 1 press, 2 repeat (GLFW). */
    public static native boolean key(int key, int action, int mods);
    public static native boolean text(String text);
    public static native boolean wantsMouse(float x, float y);
    public static native boolean wantsKeyboard();
    public static native int cursor();
    public static native void blur();
    public static native String topPanel();
    public static native String debug();
    public static native void shutdown();
    /** Layout operation (see protocol.rs Command); returns JSON for queries such as export, else null. */
    public static native String command(String json);
    /** "x,y,w,h" of the game panel in logical px while panels are docked, else null. */
    public static native String gameViewport();
}
