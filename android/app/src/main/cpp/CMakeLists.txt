cmake_minimum_required(VERSION 3.22.1)
project(sello_webp C)

# Compila libwebp oficial v1.6.0 (licencia BSD-3-Clause, 100% permisiva)
# exclusivamente para el benchmark comparativo real de WebP animado lossless.
# No se enlaza ni se incrusta dentro del formato `.sllo`.

set(CMAKE_C_STANDARD 11)

set(WEBP_BUILD_ANIM_UTILS OFF CACHE BOOL "" FORCE)
set(WEBP_BUILD_CWEBP OFF CACHE BOOL "" FORCE)
set(WEBP_BUILD_DWEBP OFF CACHE BOOL "" FORCE)
set(WEBP_BUILD_GIF2WEBP OFF CACHE BOOL "" FORCE)
set(WEBP_BUILD_IMG2WEBP OFF CACHE BOOL "" FORCE)
set(WEBP_BUILD_VWEBP OFF CACHE BOOL "" FORCE)
set(WEBP_BUILD_WEBPINFO OFF CACHE BOOL "" FORCE)
set(WEBP_BUILD_WEBPMUX OFF CACHE BOOL "" FORCE)
set(WEBP_BUILD_EXTRAS OFF CACHE BOOL "" FORCE)
set(WEBP_BUILD_LIBWEBPMUX ON CACHE BOOL "" FORCE)
set(WEBP_ENABLE_SIMD ON CACHE BOOL "" FORCE)
set(BUILD_SHARED_LIBS OFF CACHE BOOL "" FORCE)

add_subdirectory(${CMAKE_CURRENT_SOURCE_DIR}/libwebp ${CMAKE_CURRENT_BINARY_DIR}/libwebp_build)

add_library(sello_webp SHARED
    webp_bench_jni.c
)

target_include_directories(sello_webp PRIVATE
    ${CMAKE_CURRENT_SOURCE_DIR}/libwebp/src
)

target_link_libraries(sello_webp
    libwebpmux
    webpdemux
    webp
    android
    log
    m
)
