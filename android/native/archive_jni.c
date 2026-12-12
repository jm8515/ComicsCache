/*
 * JNI bridge from the Android app's Kotlin code (app.comicscache.core.format.NativeArchive)
 * to libarchive, for reading CBR (RAR 4 and RAR 5) files. Apache 2.0 licence, like the rest of
 * ComicsCache; libarchive itself is under its own BSD licence (libarchive/COPYING).
 *
 * A handle is one open libarchive reader. libarchive reads an archive front to back, so the
 * Kotlin side walks headers with next() and reads the entry it stands on with read().
 */
#include <jni.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include "archive.h"
#include "archive_entry.h"

struct reader {
    struct archive *a;
    struct archive_entry *entry;
};

static void throw_io(JNIEnv *env, const char *message) {
    jclass cls = (*env)->FindClass(env, "java/io/IOException");
    if (cls != NULL) (*env)->ThrowNew(env, cls, message != NULL ? message : "libarchive error");
}

static void throw_archive(JNIEnv *env, struct archive *a) {
    const char *m = archive_error_string(a);
    throw_io(env, m != NULL ? m : "libarchive error");
}

static struct reader *get(JNIEnv *env, jlong handle) {
    struct reader *r = (struct reader *)(intptr_t)handle;
    if (r == NULL || r->a == NULL) {
        throw_io(env, "The archive is closed");
        return NULL;
    }
    return r;
}

static jbyteArray bytes(JNIEnv *env, const void *data, size_t length) {
    if (length > INT32_MAX) {
        throw_io(env, "Too large");
        return NULL;
    }
    jbyteArray out = (*env)->NewByteArray(env, (jsize)length);
    if (out != NULL && length > 0) (*env)->SetByteArrayRegion(env, out, 0, (jsize)length, (const jbyte *)data);
    return out;
}

/* path: the file's path as UTF-8 bytes (no terminating zero). */
JNIEXPORT jlong JNICALL
Java_app_comicscache_core_format_NativeArchive_open(JNIEnv *env, jclass cls, jbyteArray path) {
    (void)cls;
    jsize length = (*env)->GetArrayLength(env, path);
    char *p = malloc((size_t)length + 1);
    if (p == NULL) {
        throw_io(env, "Out of memory");
        return 0;
    }
    (*env)->GetByteArrayRegion(env, path, 0, length, (jbyte *)p);
    p[length] = '\0';

    struct archive *a = archive_read_new();
    if (a == NULL) {
        free(p);
        throw_io(env, "Out of memory");
        return 0;
    }
    archive_read_support_format_rar(a);
    archive_read_support_format_rar5(a);
    int rc = archive_read_open_filename(a, p, 64 * 1024);
    free(p);
    if (rc != ARCHIVE_OK) {
        throw_archive(env, a);
        archive_read_free(a);
        return 0;
    }
    struct reader *r = calloc(1, sizeof(struct reader));
    if (r == NULL) {
        archive_read_free(a);
        throw_io(env, "Out of memory");
        return 0;
    }
    r->a = a;
    return (jlong)(intptr_t)r;
}

/* Moves to the next entry: true when there is one, false at the end of the archive. */
JNIEXPORT jboolean JNICALL
Java_app_comicscache_core_format_NativeArchive_next(JNIEnv *env, jclass cls, jlong handle) {
    (void)cls;
    struct reader *r = get(env, handle);
    if (r == NULL) return JNI_FALSE;
    int rc;
    do {
        rc = archive_read_next_header(r->a, &r->entry);
    } while (rc == ARCHIVE_RETRY);
    if (rc == ARCHIVE_EOF) {
        r->entry = NULL;
        return JNI_FALSE;
    }
    if (rc < ARCHIVE_WARN) {
        r->entry = NULL;
        throw_archive(env, r->a);
        return JNI_FALSE;
    }
    return JNI_TRUE;
}

/* The current entry's path as UTF-8 bytes, or the archive's own bytes if it can't convert them. */
JNIEXPORT jbyteArray JNICALL
Java_app_comicscache_core_format_NativeArchive_name(JNIEnv *env, jclass cls, jlong handle) {
    (void)cls;
    struct reader *r = get(env, handle);
    if (r == NULL || r->entry == NULL) return NULL;
    const char *name = archive_entry_pathname_utf8(r->entry);
    if (name == NULL) name = archive_entry_pathname(r->entry);
    if (name == NULL) name = "";
    return bytes(env, name, strlen(name));
}

/* True when the current entry is a regular file (not a folder, link or other special entry). */
JNIEXPORT jboolean JNICALL
Java_app_comicscache_core_format_NativeArchive_isFile(JNIEnv *env, jclass cls, jlong handle) {
    (void)cls;
    struct reader *r = get(env, handle);
    if (r == NULL || r->entry == NULL) return JNI_FALSE;
    return archive_entry_filetype(r->entry) == AE_IFREG ? JNI_TRUE : JNI_FALSE;
}

/* The current entry's unpacked size in bytes, or -1 when the archive doesn't say. */
JNIEXPORT jlong JNICALL
Java_app_comicscache_core_format_NativeArchive_size(JNIEnv *env, jclass cls, jlong handle) {
    (void)cls;
    struct reader *r = get(env, handle);
    if (r == NULL || r->entry == NULL) return -1;
    return archive_entry_size_is_set(r->entry) ? (jlong)archive_entry_size(r->entry) : -1;
}

/* True when the current entry's data is password-protected. */
JNIEXPORT jboolean JNICALL
Java_app_comicscache_core_format_NativeArchive_isEncrypted(JNIEnv *env, jclass cls, jlong handle) {
    (void)cls;
    struct reader *r = get(env, handle);
    if (r == NULL || r->entry == NULL) return JNI_FALSE;
    return archive_entry_is_encrypted(r->entry) ? JNI_TRUE : JNI_FALSE;
}

/* Reads the whole of the current entry; fails if it is bigger than limit bytes. */
JNIEXPORT jbyteArray JNICALL
Java_app_comicscache_core_format_NativeArchive_read(JNIEnv *env, jclass cls, jlong handle, jlong limit) {
    (void)cls;
    struct reader *r = get(env, handle);
    if (r == NULL) return NULL;
    if (r->entry == NULL) {
        throw_io(env, "No entry to read");
        return NULL;
    }
    if (limit < 0 || limit > INT32_MAX) limit = INT32_MAX;
    size_t capacity = 256 * 1024;
    if (archive_entry_size_is_set(r->entry)) {
        la_int64_t s = archive_entry_size(r->entry);
        if (s > limit) {
            throw_io(env, "This page is too large to open");
            return NULL;
        }
        if (s >= 0) capacity = (size_t)s + 1;
    }
    char *buffer = malloc(capacity);
    if (buffer == NULL) {
        throw_io(env, "Out of memory");
        return NULL;
    }
    size_t length = 0;
    for (;;) {
        if (length == capacity) {
            if (capacity >= (size_t)limit) {
                free(buffer);
                throw_io(env, "This page is too large to open");
                return NULL;
            }
            size_t bigger = capacity * 2;
            if (bigger > (size_t)limit) bigger = (size_t)limit;
            char *grown = realloc(buffer, bigger);
            if (grown == NULL) {
                free(buffer);
                throw_io(env, "Out of memory");
                return NULL;
            }
            buffer = grown;
            capacity = bigger;
        }
        la_ssize_t n = archive_read_data(r->a, buffer + length, capacity - length);
        if (n == 0) break;
        if (n < 0) {
            if (n == ARCHIVE_RETRY) continue;
            free(buffer);
            throw_archive(env, r->a);
            return NULL;
        }
        length += (size_t)n;
    }
    jbyteArray out = bytes(env, buffer, length);
    free(buffer);
    return out;
}

JNIEXPORT void JNICALL
Java_app_comicscache_core_format_NativeArchive_close(JNIEnv *env, jclass cls, jlong handle) {
    (void)env;
    (void)cls;
    struct reader *r = (struct reader *)(intptr_t)handle;
    if (r == NULL) return;
    if (r->a != NULL) archive_read_free(r->a);
    free(r);
}
