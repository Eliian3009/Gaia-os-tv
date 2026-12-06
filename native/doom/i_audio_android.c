#include <aaudio/AAudio.h>
#include <stdint.h>
#include <android/log.h>
#define TAG "GAIA-AUDIO"
#define LOGI(...) __android_log_print(ANDROID_LOG_INFO, TAG, __VA_ARGS__)

static AAudioStream *g_stream = NULL;

int i_audio_init(void) {
    AAudioStreamBuilder *b;
    if (AAudio_createStreamBuilder(&b) != AAUDIO_OK) return 0;
    AAudioStreamBuilder_setDirection(b, AAUDIO_DIRECTION_OUTPUT);
    AAudioStreamBuilder_setPerformanceMode(b, AAUDIO_PERFORMANCE_MODE_LOW_LATENCY);
    AAudioStreamBuilder_setFormat(b, AAUDIO_FORMAT_PCM_I16);
    AAudioStreamBuilder_setChannelCount(b, 2);
    AAudioStreamBuilder_setSampleRate(b, 48000);
    if (AAudioStreamBuilder_openStream(b, &g_stream) != AAUDIO_OK) {
        AAudioStreamBuilder_delete(b); return 0;
    }
    AAudioStreamBuilder_delete(b);
    AAudioStream_requestStart(g_stream);
    LOGI("AAudio started 48kHz stereo");
    return 1;
}

void i_audio_submit(const int16_t *samples, int frames) {
    if (g_stream) AAudioStream_write(g_stream, samples, frames, 1000000);
}

void i_audio_shutdown(void) {
    if (g_stream) { AAudioStream_requestStop(g_stream); AAudioStream_close(g_stream); g_stream = NULL; }
}