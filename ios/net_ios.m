/* Сеть на iPhone: проверка обновлений через NSURLSession. */
#import <UIKit/UIKit.h>
#import <Foundation/Foundation.h>
#include "net.h"

bool net_get(const char *url, char *out, int cap) {
    if (cap < 2) return false;
    out[0] = 0;
    @autoreleasepool {
        NSURL *u = [NSURL URLWithString:[NSString stringWithUTF8String:url]];
        if (!u) return false;
        NSMutableURLRequest *req = [NSMutableURLRequest requestWithURL:u];
        req.timeoutInterval = 8;
        [req setValue:@"pod-snos" forHTTPHeaderField:@"User-Agent"];
        [req setValue:@"application/vnd.github+json" forHTTPHeaderField:@"Accept"];
        __block NSData *got = nil;
        __block NSInteger code = 0;
        dispatch_semaphore_t done = dispatch_semaphore_create(0);
        [[[NSURLSession sharedSession] dataTaskWithRequest:req completionHandler:^(NSData *data, NSURLResponse *resp, NSError *err) {
            if (!err && [resp isKindOfClass:[NSHTTPURLResponse class]]) { code = ((NSHTTPURLResponse *)resp).statusCode; got = data; }
            dispatch_semaphore_signal(done);
        }] resume];
        if (dispatch_semaphore_wait(done, dispatch_time(DISPATCH_TIME_NOW, 12 * NSEC_PER_SEC)) != 0) return false;
        if (code != 200 || !got.length) return false;
        NSUInteger n = got.length < (NSUInteger)cap - 1 ? got.length : (NSUInteger)cap - 1;
        memcpy(out, got.bytes, n);
        out[n] = 0;
    }
    return true;
}

void net_open(const char *url) {
    NSString *s = [NSString stringWithUTF8String:url];
    dispatch_async(dispatch_get_main_queue(), ^{
        NSURL *u = [NSURL URLWithString:s];
        if (u) [[UIApplication sharedApplication] openURL:u options:@{} completionHandler:nil];
    });
}
