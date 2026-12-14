#define _GNU_SOURCE
#include <dlfcn.h>
#include <signal.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

int unlink(const char *path)
{
    const char *target = getenv("KILL_AT_UNLINK");
    const char *armed = getenv("KILL_AT_UNLINK_ARMED");
    if (target != NULL && armed != NULL && path != NULL && strcmp(path, target) == 0
        && access(armed, F_OK) == 0) {
        kill(getpid(), SIGKILL);
    }
    int (*real_unlink)(const char *) = (int (*)(const char *))dlsym(RTLD_NEXT, "unlink");
    return real_unlink(path);
}
