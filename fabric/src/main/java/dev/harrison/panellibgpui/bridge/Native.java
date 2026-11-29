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

    public static boolean isLoaded() { return loaded; }
    public static String loadError() { return loadError; }

    public static synchronized void load() {
        if (loaded || loadError != null) return;
        try {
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

    /** Pump gpui and draw the overlay into the currently bound framebuffer. False if the host failed. */
    public static native boolean frame(float logicalWidth, float logicalHeight, float scale);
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
}
