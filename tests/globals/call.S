.syntax unified
.thumb
.global run_with_base
.thumb_func
run_with_base:
    push {r4, r7, r9, lr}
    mov r9, r1
    mov r7, r1
    mov r3, r0
    mov r0, r2
    blx r3
    pop {r4, r7, r9, pc}

/* Use the linker's actual GOT slot displacement, including any reserved entries. */
.balign 4
.global state_slot
state_slot:
    .word got_state(GOT)
