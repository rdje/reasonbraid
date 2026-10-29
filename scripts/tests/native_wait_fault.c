/* Test-only Darwin waitpid boundary fault; never linked into product code. */
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/types.h>
#include <sys/wait.h>
#include <unistd.h>

static int relative_name(const char *path) {
    if (path == NULL || path[0] == '\0' || path[0] == '/') return 0;
    const char *part = path;
    for (const char *next = path;; ++next) {
        if (*next == '/' || *next == '\0') {
            size_t length = (size_t)(next - part);
            if (length == 0 || (length == 1 && part[0] == '.') ||
                (length == 2 && part[0] == '.' && part[1] == '.')) return 0;
            if (*next == '\0') return 1;
            part = next + 1;
        }
    }
}

static int private_regular(int fd) {
    struct stat held;
    return fstat(fd, &held) == 0 && S_ISREG(held.st_mode) &&
        held.st_uid == geteuid() && held.st_nlink == 1 &&
        (held.st_mode & 0777) == 0600;
}

static int selected(pid_t pid, int options) {
    const char *path = getenv("REASONBRAID_WAIT_FAULT_ARM");
    if (pid <= 0 || options != 0 || !relative_name(path)) return 0;
    int fd = open(path, O_RDONLY | O_CLOEXEC | O_NOFOLLOW);
    if (fd < 0) return 0;
    char data[96];
    ssize_t count = private_regular(fd) ? read(fd, data, sizeof(data) - 1) : -1;
    close(fd);
    if (count <= 0 || count >= (ssize_t)sizeof(data) - 1) return 0;
    data[count] = '\0';
    long parent, target;
    char extra;
    return sscanf(data, "%ld %ld %c", &parent, &target, &extra) == 2 &&
        parent == (long)getpid() && target == (long)pid;
}

static pid_t refused_waitpid(pid_t pid, int *status, int options) {
    int saved_errno = errno;
    if (!selected(pid, options)) {
        errno = saved_errno;
        /* dyld calls through to the original from the replacement image. */
        return waitpid(pid, status, options);
    }
    const char *path = getenv("REASONBRAID_WAIT_FAULT_COUNT");
    if (relative_name(path)) {
        int fd = open(path, O_WRONLY | O_APPEND | O_CLOEXEC | O_NOFOLLOW);
        if (fd >= 0) {
            if (private_regular(fd)) {
                ssize_t written = write(fd, "EIO\n", 4);
                (void)written; /* Observer failure must not consume the wait. */
            }
            close(fd);
        }
    }
    errno = EIO; /* Explicit injected boundary failure, not kernel-origin EIO. */
#ifdef REASONBRAID_FAULT_PROBE_NEGATIVE
    return 0; /* Fixed broken-instrument variant: the native control must fail. */
#else
    return -1;
#endif
}

/* Public dyld interpose tuple ABI; supported probe is Darwin arm64 only. */
__attribute__((used)) static const struct {
    const void *replacement;
    const void *original;
} wait_fault __attribute__((section("__DATA,__interpose,interposing"))) = {
    (const void *)&refused_waitpid, (const void *)&waitpid
};
