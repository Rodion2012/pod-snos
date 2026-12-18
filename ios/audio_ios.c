/* Звук на iPhone: AudioUnit RemoteIO тянет готовые отсчёты из audio_render. */
#include <AudioToolbox/AudioToolbox.h>
#include "audio.h"

static AudioUnit unit;
static int paused, playing, ready;

static OSStatus fill(void *ref, AudioUnitRenderActionFlags *flags, const AudioTimeStamp *stamp, UInt32 bus, UInt32 frames, AudioBufferList *io) {
    static float tmp[2048 * 2];
    int16_t *out = (int16_t *)io->mBuffers[0].mData;
    UInt32 done = 0;
    while (done < frames) {
        UInt32 n = frames - done;
        if (n > 2048) n = 2048;
        audio_render(tmp, (int)n);
        for (UInt32 i = 0; i < n * 2; i++) {
            float s = tmp[i];
            s = s > 1.0f ? 1.0f : s < -1.0f ? -1.0f : s;
            out[done * 2 + i] = (int16_t)(s * 32767.0f);
        }
        done += n;
    }
    return noErr;
}

void audio_open(void) {
    if (unit) return;
    AudioComponentDescription d = {0};
    d.componentType = kAudioUnitType_Output;
    d.componentSubType = kAudioUnitSubType_RemoteIO;
    d.componentManufacturer = kAudioUnitManufacturer_Apple;
    AudioComponent c = AudioComponentFindNext(NULL, &d);
    if (!c || AudioComponentInstanceNew(c, &unit)) { unit = 0; return; }
    AudioStreamBasicDescription f = {0};
    f.mSampleRate = 48000;
    f.mFormatID = kAudioFormatLinearPCM;
    f.mFormatFlags = kAudioFormatFlagIsSignedInteger | kAudioFormatFlagIsPacked;
    f.mFramesPerPacket = 1;
    f.mChannelsPerFrame = 2;
    f.mBitsPerChannel = 16;
    f.mBytesPerFrame = 4;
    f.mBytesPerPacket = 4;
    AURenderCallbackStruct cb = {fill, NULL};
    if (AudioUnitSetProperty(unit, kAudioUnitProperty_StreamFormat, kAudioUnitScope_Input, 0, &f, sizeof f) ||
        AudioUnitSetProperty(unit, kAudioUnitProperty_SetRenderCallback, kAudioUnitScope_Input, 0, &cb, sizeof cb) ||
        AudioUnitInitialize(unit)) {
        AudioComponentInstanceDispose(unit);
        unit = 0;
        return;
    }
    if (!ready) { audio_init(48000); ready = 1; }
    playing = 0;
    audio_check();
}
void audio_close(void) {
    if (!unit) return;
    AudioOutputUnitStop(unit);
    AudioUnitUninitialize(unit);
    AudioComponentInstanceDispose(unit);
    unit = 0;
    playing = 0;
}
void audio_pause(bool p) { __atomic_store_n(&paused, p, __ATOMIC_SEQ_CST); }
void audio_check(void) {
    if (!unit) return;
    int want = !__atomic_load_n(&paused, __ATOMIC_SEQ_CST);
    if (want == playing) return;
    playing = want;
    if (want) AudioOutputUnitStart(unit);
    else AudioOutputUnitStop(unit);
}
