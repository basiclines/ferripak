// raylib's platform layer for Ferripak. RetroArch owns the window, the GL context and the frame loop,
// so this only tells raylib the screen size and counts frames. Games read the RetroPad with the
// Ferripak SDK and never call raylib's input functions.

#include "rcore.c"

#define FRAMES_PER_SECOND 60.0

__attribute__((import_module("rustro"), import_name("screen_size")))
extern unsigned host_screen_size(void);

static void sync_screen_size(void) {
    unsigned packed = host_screen_size();
    int w = (int)((packed >> 16) & 0xFFFF);
    int h = (int)(packed & 0xFFFF);
    if (w <= 0 || h <= 0) return;
    if (w != CORE.Window.screen.width || h != CORE.Window.screen.height) {
        CORE.Window.screen.width = w;
        CORE.Window.screen.height = h;
        CORE.Window.display.width = w;
        CORE.Window.display.height = h;
        CORE.Window.render.width = w;
        CORE.Window.render.height = h;
        CORE.Window.currentFbo.width = w;
        CORE.Window.currentFbo.height = h;
        SetupViewport(w, h);
    }
}

int InitPlatform(void) {
    CORE.Window.ready = true;
    unsigned packed = host_screen_size();
    int w = (int)((packed >> 16) & 0xFFFF);
    int h = (int)(packed & 0xFFFF);
    if (w > 0 && h > 0) {
        CORE.Window.screen.width = w;
        CORE.Window.screen.height = h;
    }
    CORE.Window.display.width = CORE.Window.render.width = CORE.Window.currentFbo.width = CORE.Window.screen.width;
    CORE.Window.display.height = CORE.Window.render.height = CORE.Window.currentFbo.height = CORE.Window.screen.height;
    // An empty extension list: rlgl only loads extension functions through this loader.
    rlLoadExtensions(NULL);
    InitTimer();
    return 0;
}

void ClosePlatform(void) {}

// Game time advances one frame per frame, like the rest of Ferripak, so the game plays the same at
// any speed RetroArch runs it.
double GetTime(void) { return CORE.Time.frameCounter / FRAMES_PER_SECOND; }

Vector2 GetWindowScaleDPI(void) { return (Vector2){1, 1}; }

void PollInputEvents(void) {}

// The core presents the frame after the game's frame function returns.
void SwapScreenBuffer(void) {}

// raylib seeds its random numbers with time(). WASI's would import a clock the core doesn't give.
time_t time(time_t *now) {
    if (now) *now = 0;
    return 0;
}

// The core resets GL every frame, while rlgl sets some state once and assumes it stays. This puts
// that state back before raylib draws the frame, and keeps viewport synced with Core Options.
void FerripakBeginDrawing(void) {
    sync_screen_size();
    glDepthFunc(GL_LEQUAL);
    glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
    glBlendEquation(GL_FUNC_ADD);
    glEnable(GL_BLEND);
    glEnable(GL_CULL_FACE);
    RLGL.State.currentBlendMode = RL_BLEND_ALPHA;
    BeginDrawing();
}

// wasm-ld wraps each export in libc's constructors and destructors unless the module calls
// __wasm_call_ctors itself, and those reach for WASI files. Ferripak games are libraries the core
// calls every frame and raylib needs neither, so this unused reference turns the wrappers off.
void __wasm_call_ctors(void);
void (*const ferripak_no_export_wrappers)(void) = __wasm_call_ctors;

// musl keeps a stderr stream for printf's "long double" error and a stdout stream for raylib's
// puts calls, and their callbacks import WASI files. Ferripak games cannot write files, so the
// streams discard whatever reaches them.
size_t __stdio_write(FILE *file, const unsigned char *data, size_t length) { return length; }
size_t __stdout_write(FILE *file, const unsigned char *data, size_t length) { return length; }
long long __stdio_seek(FILE *file, long long offset, int whence) { return -1; }
int __stdio_close(FILE *file) { return 0; }
