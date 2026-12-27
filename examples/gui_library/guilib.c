#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <ctype.h>
#include "basic_libs.h"
#pragma comment(lib, "msimg32.lib") // No GCC/MinGW use -lmsimg32

#define STB_IMAGE_IMPLEMENTATION
#define STBI_WINDOWS_UTF8
#include "stb_image.h"

#define MAX_IMAGES 256

typedef struct {
    HBITMAP hbmp;
    int width;
    int height;
    int active;
} GuiImage;

static GuiImage images[MAX_IMAGES] = {0};


static HWND hwnd = NULL;
static HDC mem_dc = NULL;
static HBITMAP mem_bmp = NULL;
static int win_w = 0, win_h = 0;
static int is_open = 0;

// Controle de tempo (Delta Time e FPS)
static LARGE_INTEGER perf_freq;
static LARGE_INTEGER last_time;
static double delta_time = 0.016;
static double current_fps = 60.0;

static void resize_buffer(int new_w, int new_h) {
    if (new_w <= 0 || new_h <= 0) return;
    win_w = new_w;
    win_h = new_h;
    if (mem_dc) {
        HDC hdc = GetDC(hwnd);
        HBITMAP new_bmp = CreateCompatibleBitmap(hdc, win_w, win_h);
        HBITMAP old_bmp = (HBITMAP)SelectObject(mem_dc, new_bmp);
        if (old_bmp) DeleteObject(old_bmp);
        mem_bmp = new_bmp;
        ReleaseDC(hwnd, hdc);
    }
}

static LRESULT CALLBACK WndProc(HWND h, UINT msg, WPARAM wp, LPARAM lp) {
    if (msg == WM_CLOSE || msg == WM_DESTROY) {
        is_open = 0;
        PostQuitMessage(0);
        return 0;
    }
    if (msg == WM_SIZE) {
        resize_buffer(LOWORD(lp), HIWORD(lp));
        return 0;
    }
    if (msg == WM_PAINT) {
        PAINTSTRUCT ps;
        HDC hdc = BeginPaint(h, &ps);
        if (mem_dc) BitBlt(hdc, 0, 0, win_w, win_h, mem_dc, 0, 0, SRCCOPY);
        EndPaint(h, &ps);
        return 0;
    }
    return DefWindowProcA(h, msg, wp, lp);
}

static BS_Value gui_create(const BS_Value *args, size_t count, void *ud) {
    (void)ud;
    if (count != 3 || args[0].type != BS_TYPE_STRING ||
        args[1].type != BS_TYPE_NUMBER || args[2].type != BS_TYPE_NUMBER) {
        return bs_error("gui_create(titulo, largura, altura) inválido");
    }

    win_w = (int)args[1].as.number;
    win_h = (int)args[2].as.number;

    HINSTANCE hInst = GetModuleHandleA(NULL);
    WNDCLASSA wc = {0};
    wc.lpfnWndProc = WndProc;
    wc.hInstance = hInst;
    wc.hCursor = LoadCursor(NULL, IDC_ARROW);
    wc.lpszClassName = "BasicScriptWin";
    RegisterClassA(&wc);

    RECT r = {0, 0, win_w, win_h};
    AdjustWindowRect(&r, WS_OVERLAPPEDWINDOW, FALSE);

    hwnd = CreateWindowA("BasicScriptWin", args[0].as.string.data,
                         WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                         CW_USEDEFAULT, CW_USEDEFAULT,
                         r.right - r.left, r.bottom - r.top,
                         NULL, NULL, hInst, NULL);

    HDC hdc = GetDC(hwnd);
    mem_dc = CreateCompatibleDC(hdc);
    mem_bmp = CreateCompatibleBitmap(hdc, win_w, win_h);
    SelectObject(mem_dc, mem_bmp);
    SetBkMode(mem_dc, TRANSPARENT); // Texto com fundo transparente
    ReleaseDC(hwnd, hdc);

    QueryPerformanceFrequency(&perf_freq);
    QueryPerformanceCounter(&last_time);
    is_open = 1;
    return bs_bool(1);
}

static BS_Value gui_update(const BS_Value *args, size_t count, void *ud) {
    (void)args; (void)count; (void)ud;
    if (!is_open) return bs_bool(0);

    InvalidateRect(hwnd, NULL, FALSE);
    MSG msg;
    while (PeekMessageA(&msg, NULL, 0, 0, PM_REMOVE)) {
        if (msg.message == WM_QUIT) is_open = 0;
        TranslateMessage(&msg);
        DispatchMessageA(&msg);
    }

    Sleep(16);

    LARGE_INTEGER now;
    QueryPerformanceCounter(&now);
    delta_time = (double)(now.QuadPart - last_time.QuadPart) / (double)perf_freq.QuadPart;
    last_time = now;

    if (delta_time > 0.0) {
        current_fps = 1.0 / delta_time;
    }

    return bs_bool(is_open);
}

static BS_Value gui_clear(const BS_Value *args, size_t count, void *ud) {
    (void)ud;
    if (count != 3) return bs_error("gui_clear(r, g, b) espera 3 números");
    HBRUSH brush = CreateSolidBrush(RGB((int)args[0].as.number,
                                         (int)args[1].as.number,
                                         (int)args[2].as.number));
    RECT r = {0, 0, win_w, win_h};
    FillRect(mem_dc, &r, brush);
    DeleteObject(brush);
    return bs_nil();
}

static BS_Value gui_rect(const BS_Value *args, size_t count, void *ud) {
    (void)ud;
    if (count != 7) return bs_error("gui_rect(x, y, w, h, r, g, b) espera 7 números");
    HBRUSH brush = CreateSolidBrush(RGB((int)args[4].as.number,
                                         (int)args[5].as.number,
                                         (int)args[6].as.number));
    RECT r = {
        (int)args[0].as.number,
        (int)args[1].as.number,
        (int)(args[0].as.number + args[2].as.number),
        (int)(args[1].as.number + args[3].as.number)
    };
    FillRect(mem_dc, &r, brush);
    DeleteObject(brush);
    return bs_nil();
}

static BS_Value gui_text(const BS_Value *args, size_t count, void *ud) {
    (void)ud;
    if (count != 6 || args[0].type != BS_TYPE_STRING) {
        return bs_error("gui_text(texto, x, y, r, g, b) inválido");
    }
    SetTextColor(mem_dc, RGB((int)args[3].as.number,
                             (int)args[4].as.number,
                             (int)args[5].as.number));

    int wlen = MultiByteToWideChar(CP_UTF8, 0,
                                   args[0].as.string.data,
                                   (int)args[0].as.string.length,
                                   NULL, 0);
    if (wlen > 0) {
        wchar_t *wbuf = (wchar_t *)malloc(wlen * sizeof(wchar_t));
        if (wbuf) {
            MultiByteToWideChar(CP_UTF8, 0,
                                args[0].as.string.data,
                                (int)args[0].as.string.length,
                                wbuf, wlen);
            TextOutW(mem_dc, (int)args[1].as.number, (int)args[2].as.number, wbuf, wlen);
            free(wbuf);
        }
    }
    return bs_nil();
}


static BS_Value gui_mouse_x(const BS_Value *args, size_t count, void *ud) {
    (void)args; (void)count; (void)ud;
    POINT p;
    if (GetCursorPos(&p) && ScreenToClient(hwnd, &p)) {
        return bs_number((double)p.x);
    }
    return bs_number(0);
}

static BS_Value gui_mouse_y(const BS_Value *args, size_t count, void *ud) {
    (void)args; (void)count; (void)ud;
    POINT p;
    if (GetCursorPos(&p) && ScreenToClient(hwnd, &p)) {
        return bs_number((double)p.y);
    }
    return bs_number(0);
}

static int parse_key(const char *k) {
    if (!k || !k[0]) return 0;
    if (k[1] == '\0') return toupper((unsigned char)k[0]); // Letras 'A'-'Z' e números '0'-'9'
    if (strcmp(k, "SPACE") == 0) return VK_SPACE;
    if (strcmp(k, "ENTER") == 0) return VK_RETURN;
    if (strcmp(k, "ESC") == 0) return VK_ESCAPE;
    if (strcmp(k, "UP") == 0) return VK_UP;
    if (strcmp(k, "DOWN") == 0) return VK_DOWN;
    if (strcmp(k, "LEFT") == 0) return VK_LEFT;
    if (strcmp(k, "RIGHT") == 0) return VK_RIGHT;
    if (strcmp(k, "SHIFT") == 0) return VK_SHIFT;
    if (strcmp(k, "MOUSE_LEFT") == 0) return VK_LBUTTON;
    if (strcmp(k, "MOUSE_RIGHT") == 0) return VK_RBUTTON;
    return 0;
}

static BS_Value gui_is_key_down(const BS_Value *args, size_t count, void *ud) {
    (void)ud;
    if (count != 1 || args[0].type != BS_TYPE_STRING) {
        return bs_error("gui_is_key_down(tecla) espera uma string");
    }
    // Só detecta teclas se a janela do Basic Script estiver em foco
    if (GetForegroundWindow() != hwnd) return bs_bool(0);

    int vk = parse_key(args[0].as.string.data);
    if (vk == 0) return bs_bool(0);
    return bs_bool((GetAsyncKeyState(vk) & 0x8000) != 0);
}

static BS_Value gui_width(const BS_Value *args, size_t count, void *ud) {
    (void)args; (void)count; (void)ud;
    return bs_number((double)win_w);
}

static BS_Value gui_height(const BS_Value *args, size_t count, void *ud) {
    (void)args; (void)count; (void)ud;
    return bs_number((double)win_h);
}

static BS_Value gui_delta_time(const BS_Value *args, size_t count, void *ud) {
    (void)args; (void)count; (void)ud;
    return bs_number(delta_time);
}

static BS_Value gui_fps(const BS_Value *args, size_t count, void *ud) {
    (void)args; (void)count; (void)ud;
    return bs_number(current_fps);
}
static BS_Value gui_load_image(const BS_Value *args, size_t count, void *ud) {
    (void)ud;
    if (count != 1 || args[0].type != BS_TYPE_STRING) {
        return bs_error("gui_load_image(caminho) espera uma string");
    }

    int slot = -1;
    for (int i = 0; i < MAX_IMAGES; i++) {
        if (!images[i].active) { slot = i; break; }
    }
    if (slot == -1) return bs_error("Limite de imagens atingido");

    int w, h, channels;
    // Força 4 canais (RGBA) mesmo se a imagem for JPG (sem transparência)
    unsigned char *data = stbi_load(args[0].as.string.data, &w, &h, &channels, 4);
    if (!data) return bs_number(-1);

    BITMAPINFO bmi = {0};
    bmi.bmiHeader.biSize = sizeof(BITMAPINFOHEADER);
    bmi.bmiHeader.biWidth = w;
    bmi.bmiHeader.biHeight = -h; // Negativo para a imagem não ficar de cabeça para baixo
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB;

    unsigned char *dib_pixels = NULL;
    HBITMAP hbmp = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, (void**)&dib_pixels, NULL, 0);
    if (!hbmp) {
        stbi_image_free(data);
        return bs_number(-1);
    }

    // Converte RGBA -> BGRA com Alpha pré-multiplicado (exigido pelo AlphaBlend do Windows)
    int total_pixels = w * h;
    for (int i = 0; i < total_pixels; i++) {
        unsigned char r = data[i * 4 + 0];
        unsigned char g = data[i * 4 + 1];
        unsigned char b = data[i * 4 + 2];
        unsigned char a = data[i * 4 + 3];

        dib_pixels[i * 4 + 0] = (b * a) / 255; // Blue
        dib_pixels[i * 4 + 1] = (g * a) / 255; // Green
        dib_pixels[i * 4 + 2] = (r * a) / 255; // Red
        dib_pixels[i * 4 + 3] = a;             // Alpha
    }

    stbi_image_free(data);

    images[slot].hbmp = hbmp;
    images[slot].width = w;
    images[slot].height = h;
    images[slot].active = 1;

    return bs_number((double)slot);
}

static BS_Value gui_draw_image(const BS_Value *args, size_t count, void *ud) {
    (void)ud;
    if ((count != 3 && count != 5) || args[0].type != BS_TYPE_NUMBER) {
        return bs_error("gui_draw_image(id, x, y [, w, h]) inválido");
    }

    int id = (int)args[0].as.number;
    if (id < 0 || id >= MAX_IMAGES || !images[id].active) return bs_nil();

    int x = (int)args[1].as.number;
    int y = (int)args[2].as.number;
    int w = (count == 5) ? (int)args[3].as.number : images[id].width;
    int h = (count == 5) ? (int)args[4].as.number : images[id].height;

    HDC img_dc = CreateCompatibleDC(mem_dc);
    HBITMAP old_bmp = (HBITMAP)SelectObject(img_dc, images[id].hbmp);

    BLENDFUNCTION bf = {0};
    bf.BlendOp = AC_SRC_OVER;
    bf.BlendFlags = 0;
    bf.SourceConstantAlpha = 255; // Opacidade global (255 = 100%)
    bf.AlphaFormat = AC_SRC_ALPHA;

    AlphaBlend(
        mem_dc, x, y, w, h,
        img_dc, 0, 0, images[id].width, images[id].height,
        bf
    );

    SelectObject(img_dc, old_bmp);
    DeleteDC(img_dc);
    return bs_nil();
}

static BS_Value gui_free_image(const BS_Value *args, size_t count, void *ud) {
    (void)ud;
    if (count != 1 || args[0].type != BS_TYPE_NUMBER) {
        return bs_error("gui_free_image(id) espera um número");
    }
    int id = (int)args[0].as.number;
    if (id >= 0 && id < MAX_IMAGES && images[id].active) {
        DeleteObject(images[id].hbmp);
        images[id].hbmp = NULL;
        images[id].active = 0;
    }
    return bs_nil();
}


BS_MODULE("guilib")

BS_INIT {
    if (api == NULL || api->abi_version != BS_ABI_VERSION) return;
    api->register_function(api->context, "gui_create", gui_create, NULL);
    api->register_function(api->context, "gui_update", gui_update, NULL);
    api->register_function(api->context, "gui_clear", gui_clear, NULL);
    api->register_function(api->context, "gui_rect", gui_rect, NULL);
    api->register_function(api->context, "gui_text", gui_text, NULL);
    api->register_function(api->context, "gui_mouse_x", gui_mouse_x, NULL);
    api->register_function(api->context, "gui_mouse_y", gui_mouse_y, NULL);
    api->register_function(api->context, "gui_is_key_down", gui_is_key_down, NULL);
    api->register_function(api->context, "gui_width", gui_width, NULL);
    api->register_function(api->context, "gui_height", gui_height, NULL);
    api->register_function(api->context, "gui_delta_time", gui_delta_time, NULL);
    api->register_function(api->context, "gui_fps", gui_fps, NULL);
    api->register_function(api->context, "gui_load_image", gui_load_image, NULL);
    api->register_function(api->context, "gui_draw_image", gui_draw_image, NULL);
    api->register_function(api->context, "gui_free_image", gui_free_image, NULL);
}
