/* Native acquisition ownership; all descriptor flags are fixed below. */
#define _POSIX_C_SOURCE 200809L
#define PY_SSIZE_T_CLEAN
#include <Python.h>
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <string.h>
#include <unistd.h>

typedef struct {
    PyObject_HEAD
    int fd;
} OwnedFd;

static int release_fd(OwnedFd *owner)
{
    int fd = owner->fd;
    owner->fd = -1;                 /* Never retry an ambiguously closed number. */
    return fd < 0 ? 0 : close(fd);
}

static void owner_dealloc(OwnedFd *owner)
{
    PyObject *kind, *value, *trace;
    PyErr_Fetch(&kind, &value, &trace);
    if (release_fd(owner) < 0) {
        PyErr_SetFromErrno(PyExc_OSError);
        /* Report separately; do not replace the interruption already unwinding. */
        PyErr_WriteUnraisable(Py_None);
    }
    PyErr_Restore(kind, value, trace);
    Py_TYPE(owner)->tp_free((PyObject *)owner);
}

static PyObject *owner_close(OwnedFd *owner, PyObject *unused)
{
    (void)unused;
    if (release_fd(owner) < 0)
        return PyErr_SetFromErrno(PyExc_OSError);
    Py_RETURN_NONE;
}

static PyObject *owner_fileno(OwnedFd *owner, PyObject *unused)
{
    (void)unused;
    return PyLong_FromLong(owner->fd); /* Borrowed inspection DATA, not ownership. */
}

static PyMethodDef owner_methods[] = {
    {"close", (PyCFunction)owner_close, METH_NOARGS, "Claim and close exactly once."},
    {"fileno", (PyCFunction)owner_fileno, METH_NOARGS, "Borrow the live number, or -1."},
    {NULL, NULL, 0, NULL}
};

static PyObject *owner_new(PyTypeObject *type, PyObject *args, PyObject *keywords)
{
    (void)type;
    (void)args;
    (void)keywords;
    PyErr_SetString(PyExc_TypeError, "native acquisition factory required");
    return NULL;
}

static PyTypeObject owner_type = {
    PyVarObject_HEAD_INIT(NULL, 0)
    .tp_name = "_reasonbraid_owned_fd.Owner",
    .tp_basicsize = sizeof(OwnedFd),
    .tp_dealloc = (destructor)owner_dealloc,
    .tp_flags = Py_TPFLAGS_DEFAULT,
    .tp_methods = owner_methods,
    .tp_new = owner_new,
};

static PyObject *open_readonly_at(PyObject *module, PyObject *args)
{
    (void)module;
    PyObject *directory, *component;
    if (!PyArg_ParseTuple(args, "OO:open_readonly_at", &directory, &component))
        return NULL;
    if (!PyLong_CheckExact(directory) || !PyUnicode_CheckExact(component)) {
        PyErr_SetString(PyExc_TypeError, "exact directory number and component required");
        return NULL;
    }
    long fd = PyLong_AsLong(directory);
    if (fd == -1 && PyErr_Occurred())
        return NULL;
    if (fd < 0 || fd > INT_MAX) {
        PyErr_SetString(PyExc_ValueError, "live directory number required");
        return NULL;
    }
    PyObject *encoded = PyUnicode_EncodeFSDefault(component);
    if (encoded == NULL)
        return NULL;
    const char *name = PyBytes_AS_STRING(encoded);
    Py_ssize_t length = PyBytes_GET_SIZE(encoded);
    int invalid = 0;
    for (Py_ssize_t index = 0; index < length; index++) {
        unsigned char byte = (unsigned char)name[index];
        if (byte < 32 || byte == 127 || byte == '\\')
            invalid = 1;
    }
    if (length < 1 || length > 255 || memchr(name, '\0', (size_t)length)
            || memchr(name, '/', (size_t)length) || !strcmp(name, ".")
            || !strcmp(name, "..") || !strcmp(name, ".git") || invalid) {
        Py_DECREF(encoded);
        PyErr_SetString(PyExc_ValueError, "one bounded file component required");
        return NULL;
    }
    OwnedFd *owner = PyObject_New(OwnedFd, &owner_type);
    if (owner == NULL) {
        Py_DECREF(encoded);
        return NULL;
    }
    owner->fd = -1;
    /* No Python callback/bytecode occurs between the syscall and native custody. */
    owner->fd = openat((int)fd, name, O_RDONLY | O_NONBLOCK | O_NOFOLLOW | O_CLOEXEC);
    int saved_errno = errno;
    Py_DECREF(encoded);
    if (owner->fd < 0) {
        Py_DECREF(owner);
        if (PyErr_CheckSignals() < 0)
            return NULL;
        errno = saved_errno;
        return PyErr_SetFromErrnoWithFilenameObject(PyExc_OSError, component);
    }
    if (PyErr_CheckSignals() < 0) {
        Py_DECREF(owner);
        return NULL;
    }
    return (PyObject *)owner;
}

static PyObject *open_directory_path(PyObject *module, PyObject *path)
{
    (void)module;
    if (!PyUnicode_CheckExact(path)) {
        PyErr_SetString(PyExc_TypeError, "exact absolute directory path required");
        return NULL;
    }
    PyObject *encoded = PyUnicode_EncodeFSDefault(path);
    if (encoded == NULL)
        return NULL;
    const char *name = PyBytes_AS_STRING(encoded);
    Py_ssize_t length = PyBytes_GET_SIZE(encoded);
    if (length < 1 || length > PATH_MAX || name[0] != '/'
            || memchr(name, '\0', (size_t)length)) {
        Py_DECREF(encoded);
        PyErr_SetString(PyExc_ValueError, "bounded absolute directory path required");
        return NULL;
    }
    OwnedFd *owner = PyObject_New(OwnedFd, &owner_type);
    if (owner == NULL) {
        Py_DECREF(encoded);
        return NULL;
    }
    owner->fd = -1;
    owner->fd = open(name, O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC);
    int saved_errno = errno;
    Py_DECREF(encoded);
    if (owner->fd < 0) {
        Py_DECREF(owner);
        if (PyErr_CheckSignals() < 0)
            return NULL;
        errno = saved_errno;
        return PyErr_SetFromErrnoWithFilenameObject(PyExc_OSError, path);
    }
    if (PyErr_CheckSignals() < 0) {
        Py_DECREF(owner);
        return NULL;
    }
    return (PyObject *)owner;
}

static PyMethodDef methods[] = {
    {"open_readonly_at", open_readonly_at, METH_VARARGS, "Fixed private-file acquisition."},
    {"open_directory_path", open_directory_path, METH_O, "Fixed validation-directory acquisition."},
    {NULL, NULL, 0, NULL}
};
static struct PyModuleDef definition = {
    PyModuleDef_HEAD_INIT,
    .m_name = "_reasonbraid_owned_fd",
    .m_size = -1,
    .m_methods = methods,
};
PyMODINIT_FUNC PyInit__reasonbraid_owned_fd(void)
{
    if (PyType_Ready(&owner_type) < 0)
        return NULL;
    PyObject *module = PyModule_Create(&definition);
    if (module == NULL)
        return NULL;
    if (PyModule_AddIntConstant(module, "ABI_VERSION", 2) < 0) {
        Py_DECREF(module);
        return NULL;
    }
    return module;
}
