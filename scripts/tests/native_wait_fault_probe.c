/* Actual owned native children qualify the test instrument, not a Node owner. */
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/types.h>
#include <sys/wait.h>
#include <unistd.h>

#define REQUIRE(condition) do { \
    if (!(condition)) { \
        fputs("native wait instrument control failed\n", stderr); \
        exit(1); \
    } \
} while (0)

static void arm(pid_t parent, pid_t target) {
    int fd = open(getenv("REASONBRAID_WAIT_FAULT_ARM"),
                  O_WRONLY | O_CREAT | O_TRUNC | O_CLOEXEC, 0600);
    REQUIRE(fd >= 0);
    REQUIRE(dprintf(fd, "%ld %ld\n", (long)parent, (long)target) > 0);
    REQUIRE(close(fd) == 0);
}

static void short_child(int code, int wrong_parent) {
    pid_t child = fork();
    REQUIRE(child >= 0);
    if (child == 0) _exit(code);
    if (wrong_parent) arm(getpid() + 1, child);
    int status = -1;
    REQUIRE(waitpid(child, &status, 0) == child);
    REQUIRE(WIFEXITED(status) && WEXITSTATUS(status) == code);
}

int main(void) {
    /* No arm and a wrong parent both leave real short-child waits intact. */
    short_child(11, 0);
    short_child(13, 1);
    int channel[2];
    REQUIRE(pipe(channel) == 0);
    pid_t child = fork();
    REQUIRE(child >= 0);
    if (child == 0) {
        close(channel[1]);
        char byte;
        ssize_t count = read(channel[0], &byte, 1);
        close(channel[0]);
        _exit(count == 1 && byte == 'q' ? 31 : 32);
    }
    close(channel[0]);
    arm(getpid(), child);
    short_child(17, 0); /* Wrong PID remains a native wait. */
    int status = -7;
    REQUIRE(waitpid(child, &status, WNOHANG) == 0); /* Live owned child, no consume. */
    REQUIRE(status == -7);
    for (int index = 0; index < 2; ++index) {
        errno = 0;
        REQUIRE(waitpid(child, &status, 0) == -1 && errno == EIO);
        REQUIRE(status == -7);
    }
    /* This standalone instrument knows its injected calls never entered the
       kernel. It is not a lost-wait controller and has no uncertain wait to retry. */
    REQUIRE(unlink(getenv("REASONBRAID_WAIT_FAULT_ARM")) == 0);
    REQUIRE(write(channel[1], "q", 1) == 1);
    REQUIRE(close(channel[1]) == 0);
    REQUIRE(waitpid(child, &status, 0) == child);
    REQUIRE(WIFEXITED(status) && WEXITSTATUS(status) == 31);
    puts("actual native probe: unarmed/wrong-parent/wrong-PID/nonblocking waits pass; two labeled EIOs consume no status; released original child reaped once");
    return 0;
}
