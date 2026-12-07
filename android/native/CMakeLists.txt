# The Android app's RAR reader: libarchive (BSD), built from the pinned source in libarchive/
# (a git submodule), with a small JNI layer in archive_jni.c. Nothing prebuilt is downloaded.
#
# Two builds use this file:
# - the app (android/app/build.gradle.kts), through the Android NDK, for every phone ABI;
# - the core tests (android/core/build.gradle.kts), for the computer running them, with
#   -DJNI_HOME=<a JDK> so jni.h can be found.
cmake_minimum_required(VERSION 3.22)
project(comicscache_archive C)

if(NOT EXISTS "${CMAKE_CURRENT_SOURCE_DIR}/libarchive/CMakeLists.txt")
  message(FATAL_ERROR
    "The libarchive source is missing. From the repository folder run:\n"
    "  git submodule update --init android/native/libarchive")
endif()

# Only the RAR 4 and RAR 5 readers are used, and they need no outside libraries, so every
# optional library and every libarchive program is turned off. That keeps the build the same on
# every machine and links nothing that isn't in this repository.
# Warnings in libarchive are not made errors (its Debug default), since a new compiler can add some.
foreach(opt
    ENABLE_MBEDTLS ENABLE_NETTLE ENABLE_OPENSSL ENABLE_LIBB2 ENABLE_LZ4 ENABLE_LZO ENABLE_LZMA
    ENABLE_ZSTD ENABLE_ZLIB ENABLE_BZip2 ENABLE_LIBXML2 ENABLE_EXPAT ENABLE_WIN32_XMLLITE
    ENABLE_PCREPOSIX ENABLE_PCRE2POSIX ENABLE_LIBGCC ENABLE_CNG ENABLE_TAR ENABLE_CPIO ENABLE_CAT
    ENABLE_UNZIP ENABLE_XATTR ENABLE_ACL ENABLE_ICONV ENABLE_TEST ENABLE_COVERAGE ENABLE_INSTALL ENABLE_WERROR)
  set(${opt} OFF CACHE BOOL "" FORCE)
endforeach()
set(BUILD_SHARED_LIBS OFF CACHE BOOL "" FORCE)
set(CMAKE_POSITION_INDEPENDENT_CODE ON)
# Only the JNI functions are exported; the linker drops the parts of libarchive that aren't used.
set(CMAKE_C_VISIBILITY_PRESET hidden)
if(NOT MSVC)
  add_compile_options(-ffunction-sections -fdata-sections)
endif()

add_subdirectory(libarchive EXCLUDE_FROM_ALL)

add_library(comicscache_archive SHARED archive_jni.c)
target_link_libraries(comicscache_archive PRIVATE archive_static)
target_compile_definitions(comicscache_archive PRIVATE LIBARCHIVE_STATIC)
if(NOT MSVC AND NOT APPLE)
  target_link_options(comicscache_archive PRIVATE "-Wl,--gc-sections")
endif()

if(ANDROID)
  # 16 KB pages, which Android 15 and newer phones (and Google Play) expect.
  target_link_options(comicscache_archive PRIVATE "-Wl,-z,max-page-size=16384")
  # Reproducible builds (F-Droid checks its own build of the app against ours): no random build ID,
  # and no folder names from the computer that built it inside the library.
  target_link_options(comicscache_archive PRIVATE "-Wl,--build-id=none" "-Wl,--hash-style=gnu")
  get_filename_component(repo_root "${CMAKE_CURRENT_SOURCE_DIR}/../.." ABSOLUTE)
  target_compile_options(comicscache_archive PRIVATE "-ffile-prefix-map=${repo_root}=.")
  target_compile_options(archive_static PRIVATE "-ffile-prefix-map=${repo_root}=.")
else()
  if(NOT JNI_HOME)
    message(FATAL_ERROR "Pass -DJNI_HOME=<path to a JDK> so jni.h can be found.")
  endif()
  file(GLOB jni_md "${JNI_HOME}/include/*/jni_md.h")
  list(GET jni_md 0 jni_md)
  get_filename_component(jni_md_dir "${jni_md}" DIRECTORY)
  target_include_directories(comicscache_archive PRIVATE "${JNI_HOME}/include" "${jni_md_dir}")
  # One fixed folder for the library on every platform and generator, for java.library.path.
  set_target_properties(comicscache_archive PROPERTIES
    LIBRARY_OUTPUT_DIRECTORY "${CMAKE_BINARY_DIR}/lib"
    LIBRARY_OUTPUT_DIRECTORY_RELEASE "${CMAKE_BINARY_DIR}/lib"
    RUNTIME_OUTPUT_DIRECTORY "${CMAKE_BINARY_DIR}/lib"
    RUNTIME_OUTPUT_DIRECTORY_RELEASE "${CMAKE_BINARY_DIR}/lib")
endif()
