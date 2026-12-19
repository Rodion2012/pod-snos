/* Оболочка для iPhone: окно, касания, OpenGL ES 3 и кадровый цикл. Игра — тот же код на C, что и на Android. */
#import <UIKit/UIKit.h>
#import <OpenGLES/EAGL.h>
#import <OpenGLES/ES3/gl.h>
#import <GameController/GameController.h>
#include "game.h"
#include "gpu.h"
#include "audio.h"

/* ---- экран для gpu.c ---- */
static EAGLContext *ctx;
static GLuint screen_fbo, screen_rb;
static GLint screen_w, screen_h;

int ios_gl_create(void) {
    ctx = [[EAGLContext alloc] initWithAPI:kEAGLRenderingAPIOpenGLES3];
    if (!ctx) return 1;
    return [EAGLContext setCurrentContext:ctx] ? 0 : 2;
}
void ios_gl_destroy(void) {
    [EAGLContext setCurrentContext:nil];
    ctx = nil;
    screen_fbo = screen_rb = 0;
    screen_w = screen_h = 0;
}
bool ios_gl_attach(void *layer) {
    if (!ctx) return false;
    [EAGLContext setCurrentContext:ctx];
    if (!screen_fbo) glGenFramebuffers(1, &screen_fbo);
    if (!screen_rb) glGenRenderbuffers(1, &screen_rb);
    glBindFramebuffer(GL_FRAMEBUFFER, screen_fbo);
    glBindRenderbuffer(GL_RENDERBUFFER, screen_rb);
    if (![ctx renderbufferStorage:GL_RENDERBUFFER fromDrawable:(__bridge CAEAGLLayer *)layer]) return false;
    glFramebufferRenderbuffer(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_RENDERBUFFER, screen_rb);
    glGetRenderbufferParameteriv(GL_RENDERBUFFER, GL_RENDERBUFFER_WIDTH, &screen_w);
    glGetRenderbufferParameteriv(GL_RENDERBUFFER, GL_RENDERBUFFER_HEIGHT, &screen_h);
    return screen_w > 0 && screen_h > 0 && glCheckFramebufferStatus(GL_FRAMEBUFFER) == GL_FRAMEBUFFER_COMPLETE;
}
void ios_gl_detach(void) {
    if (screen_fbo) glDeleteFramebuffers(1, &screen_fbo);
    if (screen_rb) glDeleteRenderbuffers(1, &screen_rb);
    screen_fbo = screen_rb = 0;
    screen_w = screen_h = 0;
}
bool ios_gl_size(int *w, int *h) {
    *w = screen_w;
    *h = screen_h;
    return screen_w > 0 && screen_h > 0;
}
unsigned ios_gl_fbo(void) { return screen_fbo; }
bool ios_gl_present(void) {
    glBindRenderbuffer(GL_RENDERBUFFER, screen_rb);
    return [ctx presentRenderbuffer:GL_RENDERBUFFER];
}

/* ---- игра ---- */
static Game *game;
static int hud_w, hud_h;
static uint32_t *hud;
static int hud_capacity;
static bool need_attach = true, attached, dead;
static int gpu_code;
static UITouch *slots[10];

/* геймпад: DualSense, GameSir и любой «расширенный» контроллер из системы GameController */
static Pad read_pad(void) {
    Pad p = {0};
    for (GCController *c in [GCController controllers]) {
        GCExtendedGamepad *g = c.extendedGamepad;
        if (!g) continue;
        p.connected = true;
        p.lx = g.leftThumbstick.xAxis.value;  p.ly = -g.leftThumbstick.yAxis.value;
        p.rx = g.rightThumbstick.xAxis.value; p.ry = -g.rightThumbstick.yAxis.value;
        p.lt = g.leftTrigger.value;           p.rt = g.rightTrigger.value;
        uint32_t b = 0;
        if (g.buttonA.pressed) b |= PAD_A;
        if (g.buttonB.pressed) b |= PAD_B;
        if (g.buttonX.pressed) b |= PAD_X;
        if (g.buttonY.pressed) b |= PAD_Y;
        if (g.leftShoulder.pressed) b |= PAD_LB;
        if (g.rightShoulder.pressed) b |= PAD_RB;
        if (g.buttonMenu.pressed) b |= PAD_START;
        if (@available(iOS 13.0, *)) { if (g.buttonOptions && g.buttonOptions.pressed) b |= PAD_BACK; }
        if (@available(iOS 12.1, *)) {
            if (g.leftThumbstickButton.pressed) b |= PAD_LS;
            if (g.rightThumbstickButton.pressed) b |= PAD_RS;
        }
        if (g.dpad.up.pressed) b |= PAD_UP;
        if (g.dpad.down.pressed) b |= PAD_DOWN;
        if (g.dpad.left.pressed) b |= PAD_LEFT;
        if (g.dpad.right.pressed) b |= PAD_RIGHT;
        p.buttons = b;
        break;
    }
    return p;
}

static void send_touch(UITouch *t, UIView *view, int phase) {
    int id = -1;
    for (int i = 0; i < 10; i++)
        if (slots[i] == t) id = i;
    if (phase == PHASE_DOWN && id < 0)
        for (int i = 0; i < 10; i++)
            if (!slots[i]) { slots[i] = t; id = i; break; }
    if (id < 0 || !game || hud_w < 1) return;
    CGPoint p = [t locationInView:view];
    CGSize s = view.bounds.size;
    Touch e = {id, phase, (float)(p.x / s.width) * hud_w, (float)(p.y / s.height) * hud_h};
    game_touch(game, e);
    if (phase == PHASE_UP) slots[id] = nil;
}
static void release_touches(UIView *view) {
    for (int i = 0; i < 10; i++)
        if (slots[i]) {
            if (game && hud_w > 0) game_touch(game, (Touch){i, PHASE_UP, 0, 0});
            slots[i] = nil;
        }
}

@interface GameView : UIView
@end
@implementation GameView
+ (Class)layerClass { return [CAEAGLLayer class]; }
- (instancetype)initWithFrame:(CGRect)frame {
    self = [super initWithFrame:frame];
    self.multipleTouchEnabled = YES;
    self.opaque = YES;
    self.backgroundColor = [UIColor blackColor];
    CAEAGLLayer *l = (CAEAGLLayer *)self.layer;
    l.opaque = YES;
    l.drawableProperties = @{kEAGLDrawablePropertyRetainedBacking : @NO, kEAGLDrawablePropertyColorFormat : kEAGLColorFormatRGBA8};
    CGFloat scale = UIScreen.mainScreen.nativeScale;
    self.contentScaleFactor = scale > 2 ? 2 : scale; /* картинку считаем в меньшем размере, большего не нужно */
    return self;
}
- (void)layoutSubviews {
    [super layoutSubviews];
    need_attach = true;
}
- (void)touchesBegan:(NSSet<UITouch *> *)touches withEvent:(UIEvent *)event {
    for (UITouch *t in touches) send_touch(t, self, PHASE_DOWN);
}
- (void)touchesMoved:(NSSet<UITouch *> *)touches withEvent:(UIEvent *)event {
    for (UITouch *t in touches) send_touch(t, self, PHASE_MOVE);
}
- (void)touchesEnded:(NSSet<UITouch *> *)touches withEvent:(UIEvent *)event {
    for (UITouch *t in touches) send_touch(t, self, PHASE_UP);
}
- (void)touchesCancelled:(NSSet<UITouch *> *)touches withEvent:(UIEvent *)event {
    for (UITouch *t in touches) send_touch(t, self, PHASE_UP);
}
@end

@interface GameController : UIViewController
@end
@implementation GameController
- (void)loadView { self.view = [[GameView alloc] initWithFrame:UIScreen.mainScreen.bounds]; }
- (BOOL)prefersStatusBarHidden { return YES; }
- (BOOL)prefersHomeIndicatorAutoHidden { return YES; }
- (UIRectEdge)preferredScreenEdgesDeferringSystemGestures { return UIRectEdgeAll; }
- (UIInterfaceOrientationMask)supportedInterfaceOrientations { return UIInterfaceOrientationMaskLandscape; }
- (BOOL)shouldAutorotate { return YES; }
@end

@interface AppDelegate : UIResponder <UIApplicationDelegate>
@property(strong, nonatomic) UIWindow *window;
@property(strong, nonatomic) CADisplayLink *link;
@property(strong, nonatomic) GameController *controller;
@end

@implementation AppDelegate {
    CFTimeInterval last;
}
- (BOOL)application:(UIApplication *)app didFinishLaunchingWithOptions:(NSDictionary *)options {
    app.idleTimerDisabled = YES;
    NSString *docs = NSSearchPathForDirectoriesInDomains(NSDocumentDirectory, NSUserDomainMask, YES).firstObject;
    game = game_new(docs.UTF8String);
    audio_open();
    gpu_code = gpu_init();
    self.controller = [GameController new];
    self.window = [[UIWindow alloc] initWithFrame:UIScreen.mainScreen.bounds];
    self.window.rootViewController = self.controller;
    [self.window makeKeyAndVisible];
    if (gpu_code) {
        dead = true;
        UILabel *l = [[UILabel alloc] initWithFrame:self.controller.view.bounds];
        l.text = [NSString stringWithFormat:@"Видеочип не подошёл (код %d)", gpu_code];
        l.textColor = UIColor.whiteColor;
        l.textAlignment = NSTextAlignmentCenter;
        l.autoresizingMask = UIViewAutoresizingFlexibleWidth | UIViewAutoresizingFlexibleHeight;
        [self.controller.view addSubview:l];
        return YES;
    }
    self.link = [CADisplayLink displayLinkWithTarget:self selector:@selector(frame:)];
    [self.link addToRunLoop:NSRunLoop.mainRunLoop forMode:NSRunLoopCommonModes];
    return YES;
}
- (void)applicationWillResignActive:(UIApplication *)app {
    if (dead) return;
    self.link.paused = YES;
    release_touches(self.controller.view);
    game_suspend(game);
    audio_pause(true);
    audio_check();
    glFinish(); /* в фоне видеочип трогать нельзя */
}
- (void)applicationDidBecomeActive:(UIApplication *)app {
    if (dead) return;
    last = 0;
    self.link.paused = NO;
    audio_pause(false);
    audio_check();
}
- (void)frame:(CADisplayLink *)link {
    float dt = last > 0 ? (float)(link.timestamp - last) : 1.0f / 60;
    last = link.timestamp;
    if (dt > 0.1f) dt = 0.1f;
    if (need_attach) {
        if (attached) gpu_detach();
        attached = gpu_attach((__bridge void *)self.controller.view.layer);
        need_attach = !attached;
        if (!attached) return;
    }
    int sw, sh;
    if (!gpu_size(&sw, &sh)) { need_attach = true; return; }
    hud_h = sh < 720 ? sh : 720;
    hud_w = hud_h * sw / sh / 2 * 2;
    audio_check();
    { Pad pad = read_pad(); game_pad(game, &pad, dt); }
    game_update(game, dt);
    if (hud_w * hud_h > hud_capacity) {
        hud_capacity = hud_w * hud_h;
        hud = realloc(hud, (size_t)hud_capacity * 4);
    }
    if (!gpu_frame(game, hud, hud_w, hud_h, dt)) {
        /* контекст пропал: создаём заново */
        gpu_shutdown();
        attached = false;
        need_attach = true;
        if (gpu_init()) { dead = true; self.link.paused = YES; }
    }
}
@end

int main(int argc, char *argv[]) {
    @autoreleasepool {
        return UIApplicationMain(argc, argv, nil, NSStringFromClass([AppDelegate class]));
    }
}
