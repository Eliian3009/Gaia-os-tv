#include <stdlib.h>
static int g_save_dir_set = 0;
void patch_save_dir(void) {
    if (g_save_dir_set) return;
    setenv("HOME", "/sdcard/Android/data/org.gaiatv.gaia/files/doom_saves", 1);
    g_save_dir_set = 1;
}