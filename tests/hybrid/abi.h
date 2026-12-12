#pragma once
#include <stdint.h>

#define WINDOW 0x11000000u
#define TEXT   0x11c00000u
#define SLOT   0x4000u
#define NODES  128u

struct node {
    struct node *next;
    unsigned value;
};
