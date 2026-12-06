#include "doomgeneric.h"
#include "doomkeys.h"
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <windows.h>

static uint32_t g_frame_rgba[DOOMGENERIC_RESX * DOOMGENERIC_RESY];

#define KEYQ_SIZE 128
static unsigned short g_key_queue[KEYQ_SIZE];
static int g_key_r = 0;
static int g_key_w = 0;

void dg_push_key(int pressed, unsigned char doom_key) {
    unsigned short kd = (unsigned short)((pressed << 8) | doom_key);
    int next = (g_key_w + 1) % KEYQ_SIZE;
    if (next != g_key_r) {
        g_key_queue[g_key_w] = kd;
        g_key_w = next;
    }
}

void DG_Init(void) {
    if (!DG_ScreenBuffer) {
        DG_ScreenBuffer = (uint32_t*)calloc(DOOMGENERIC_RESX * DOOMGENERIC_RESY, sizeof(uint32_t));
    }
}

void DG_DrawFrame(void) {
    if (!DG_ScreenBuffer) return;
    for (int i = 0; i < DOOMGENERIC_RESX * DOOMGENERIC_RESY; i++) {
        uint32_t px = DG_ScreenBuffer[i];
        uint8_t r = (px >> 16) & 0xFF;
        uint8_t g = (px >> 8)  & 0xFF;
        uint8_t b =  px        & 0xFF;
        g_frame_rgba[i] = 0xFF000000u | ((uint32_t)b << 16) | ((uint32_t)g << 8) | (uint32_t)r;
    }
}

void DG_SleepMs(uint32_t ms) {
    Sleep(ms);
}

uint32_t DG_GetTicksMs(void) {
    return (uint32_t)GetTickCount();
}

int DG_GetKey(int* pressed, unsigned char* doomKey) {
    if (g_key_r == g_key_w) return 0;
    unsigned short kd = g_key_queue[g_key_r];
    g_key_r = (g_key_r + 1) % KEYQ_SIZE;
    *pressed = (kd >> 8) & 1;
    *doomKey = kd & 0xFF;
    return 1;
}

void DG_SetWindowTitle(const char * title) { (void)title; }

void patch_save_dir(void) {
    // No-op
}

void dg_init_campaign(const char* iwad_path, int arg1_num, int arg2_num, int is_doom2, int skill, int idkfa) {
    DG_Init();

    static char arg0[] = "doom";
    static char arg_iwad[] = "-iwad";
    static char buf_iwad[512];
    static char arg_warp[] = "-warp";
    static char buf_w1[16];
    static char buf_w2[16];
    static char arg_skill[] = "-skill";
    static char buf_skill[8];

    strncpy(buf_iwad, iwad_path, sizeof(buf_iwad) - 1);
    buf_iwad[sizeof(buf_iwad) - 1] = '\0';

    buf_skill[0] = (char)('0' + (skill < 1 ? 3 : (skill > 5 ? 5 : skill)));
    buf_skill[1] = '\0';

    if (is_doom2) {
        int m = arg1_num < 1 ? 1 : (arg1_num > 32 ? 32 : arg1_num);
        buf_w1[0] = (char)('0' + (m / 10));
        buf_w1[1] = (char)('0' + (m % 10));
        buf_w1[2] = '\0';
        char* argv[] = { arg0, arg_iwad, buf_iwad, arg_warp, buf_w1, arg_skill, buf_skill, NULL };
        doomgeneric_Create(7, argv);
    } else {
        int ep = arg1_num < 1 ? 1 : (arg1_num > 4 ? 4 : arg1_num);
        int mp = arg2_num < 1 ? 1 : (arg2_num > 9 ? 9 : arg2_num);
        buf_w1[0] = (char)('0' + ep); buf_w1[1] = '\0';
        buf_w2[0] = (char)('0' + mp); buf_w2[1] = '\0';
        char* argv[] = { arg0, arg_iwad, buf_iwad, arg_warp, buf_w1, buf_w2, arg_skill, buf_skill, NULL };
        doomgeneric_Create(8, argv);
    }

    if (idkfa) {
        const char* cheat = "idkfa";
        for (int i = 0; cheat[i] != '\0'; i++) {
            dg_push_key(1, (unsigned char)cheat[i]);
            dg_push_key(0, (unsigned char)cheat[i]);
        }
    }
}

void dg_tick(void) {
    doomgeneric_Tick();
}

const uint8_t* dg_get_rgba_buffer(int* out_w, int* out_h) {
    *out_w = DOOMGENERIC_RESX;
    *out_h = DOOMGENERIC_RESY;
    return (const uint8_t*)g_frame_rgba;
}
