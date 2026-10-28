#include <sys/socket.h>
#include <sys/types.h>
#include <fcntl.h>
#include <spawn.h>
#include <unistd.h>
#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>

static void fail(const char *message) { perror(message); exit(1); }
static int end(int fd) {
    char byte;
    ssize_t result = read(fd, &byte, 1);
    if (result == 0) return 1;
    if (result == -1 && (errno == EAGAIN || errno == EWOULDBLOCK)) return 0;
    if (result > 0) { fprintf(stderr, "unexpected data on controlled peer\n"); exit(1); }
    fail("controlled peer read"); return -1;
}
int main(int argc, char **argv) {
    if (argc != 2 || access(argv[1], F_OK) == 0) return 2;
    for (int iteration = 0; iteration < 16; ++iteration) {
        int sockets[2], pipes[2];
        if (socketpair(AF_UNIX, SOCK_STREAM, 0, sockets) || pipe(pipes)) fail("pair");
        int descriptors[] = {sockets[0], sockets[1], pipes[0], pipes[1]};
        for (int i = 0; i < 4; ++i) {
            if (fcntl(descriptors[i], F_SETFD, FD_CLOEXEC) == -1 ||
                fcntl(descriptors[i], F_SETFL, O_NONBLOCK) == -1) fail("flags");
        }
        posix_spawn_file_actions_t actions;
        if (posix_spawn_file_actions_init(&actions) ||
            posix_spawn_file_actions_adddup2(&actions, sockets[1], STDOUT_FILENO) ||
            posix_spawn_file_actions_adddup2(&actions, pipes[1], STDERR_FILENO)) return 3;
        pid_t pid = -1; /* On failure this is diagnostic data, never a wait/signal handle. */
        char *arguments[] = {argv[1], NULL};
        char *environment[] = {NULL};
        int result = posix_spawn(&pid, argv[1], &actions, NULL, arguments, environment);
        if (posix_spawn_file_actions_destroy(&actions)) return 4;
        if (result != ENOENT) { printf("unexpected spawn result=%d\n", result); return 5; }
        int socket_writer = sockets[1], pipe_writer = pipes[1];
        sockets[1] = pipes[1] = -1; /* Claim exact originals before native close, no retry. */
        int socket_close = close(socket_writer), socket_close_errno = errno;
        int pipe_close = close(pipe_writer), pipe_close_errno = errno;
        if (socket_close || pipe_close) {
            fprintf(stderr, "close originals socket=%d errno=%d pipe=%d errno=%d\n",
                    socket_close, socket_close_errno, pipe_close, pipe_close_errno);
            return 8;
        }
        errno = 0; int socket_flag = fcntl(socket_writer, F_GETFD), socket_errno = errno;
        errno = 0; int pipe_flag = fcntl(pipe_writer, F_GETFD), pipe_errno = errno;
        if (socket_flag != -1 || socket_errno != EBADF || pipe_flag != -1 || pipe_errno != EBADF)
            return 6; /* Only exact known originals inspected; no FD adoption/table sweep. */
        int complete = 0;
        for (int observation = 0; observation < 100; ++observation) {
            int socket_end = end(sockets[0]), pipe_end = end(pipes[0]);
            printf("native failed spawn iteration=%d observation=%d errno=%d pid-data=%d parent-originals-EBADF=1 socket-eof=%d pipe-eof=%d\n",
                   iteration, observation, result, pid, socket_end, pipe_end);
            if (socket_end && pipe_end) { complete = 1; break; }
            struct timespec delay = {0, 10000000};
            if (nanosleep(&delay, NULL)) fail("observation delay");
        }
        if (!complete) return 7;
        int socket_reader_close = close(sockets[0]);
        int pipe_reader_close = close(pipes[0]);
        if (socket_reader_close || pipe_reader_close) return 9;
    }
    return 0;
}
