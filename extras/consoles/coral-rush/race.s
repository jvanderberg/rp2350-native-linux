; SPDX-License-Identifier: MIT
; Coral Rush - NTSC LoROM. Registers and game state are 16 bit except at
; the PPU, joypad and sound interfaces. Direct page and DBR stay at zero.
.setcpu "65816"
.smart
.include "longbranch.mac"

title = 0
ready = 1
race = 2
paused = 3
won = 4
lost = 5

mode = $00
clock = $02
pad = $04
pressed = $06
speed = $08
player = $0a
drift = $0c
nitro = $0e
boost = $10
crash = $12
sector = $14
miles = $16
fraction = $18
seconds = $1a
ticks = $1c
banner = $1e
bend = $20
scroll = $22
phase = $24
stripe = $26
passed = $28
dist = $30                  ; three cars, distance in 1/64 depth steps
lane = $36
cycle = $3c
depth = $40
center = $42
radius = $44
attr = $48
object_x = $4a
size_id = $4c
palette = $50
digits = $52
text_color = $54
best = $56
poles = $5a
muted = $5c
song_row = $5e
song_timer = $60
loaded = $62
facing = $64
lean = $66
shade = $68
sprite_x = $6a
oam = $0200
hud = $0800

.segment "CODE"
.a8
.i16
reset:
    sei
    clc
    xce
    cld
    rep #$38
    ldx #$1fff
    txs
    lda #0
    tcd
    ldx #$0ffe
:   sta $00,x
    dex
    dex
    bpl :-
    sep #$20
    lda #$80
    sta $2100
    stz $4200
    stz $420b
    stz $420c
    stz $420d
    jsr sound_init
    ; Mode 1 with priority text. OBJ starts at VRAM byte $c000.
    lda #$09
    sta $2105
    lda #$23
    sta $2101
    stz $2106
    lda #$50
    sta $2107
    lda #$55
    sta $2108
    lda #$5c
    sta $2109
    stz $210b
    lda #4
    sta $210c
    ldx #5
:   stz $210d,x
    stz $210d,x
    dex
    bpl :-
    ; The PPU fetches visible lines 1..224. Start each map at row
    ; zero so the last scanline never samples the next VRAM region.
    lda #$ff
    sta $210e
    sta $210e
    sta $2110
    sta $2110
    sta $2112
    sta $2112
    stz $212e
    stz $212f
    stz $2130
    stz $2131
    stz $2133
    lda #$17
    sta $212c
    stz $212d
    lda #$80
    sta $2115
    ldx #$1801
    stx $4300
    .macro upload source, count, dest
        ldx #dest
        stx $2116
        ldx #.loword(source)
        stx $4302
        lda #.bankbyte(source)
        sta $4304
        ldx #count
        stx $4305
        lda #1
        sta $420b
    .endmacro
    ; Full 8bpp title in Mode 3. BG1 map immediately after the image.
    lda #3
    sta $2105
    lda #$70
    sta $2107
    lda #1
    sta $212c
    upload title_a, 32768, 0
    upload title_b, 24576+1792, $4000
    ldx #$2200
    stx $4300
    stz $2121
    ldx #.loword(title_b+24576+1792)
    stx $4302
    ldx #512
    stx $4305
    sta $420b
    lda #$ff
    sta loaded
    ldx #$0d02
    stx $4310
    lda #3
    sta $4314
    lda $4210
    lda #$81
    sta $4200
    rep #$20
    jsr start
    stz mode
    lda #$3fe0
    sta song_row
main:
    jsr update
    jsr render
    wai
    sep #$20
    jsr display
:   lda $4212
    and #1
    bne :-
    rep #$20
    lda pad
    eor #$ffff
    and $4218
    sta pressed
    lda $4218
    sta pad
    jmp main

nmi:
    bit $4210
    rti

.a8
; Transfer the display list during vertical blank. Channel 1 supplies
; the horizontal offset for each road scanline during active display.
display:
    stz $420c
    lda mode
    bne @course
    ; Pulse the title prompt. Allow the auto joypad scan to start.
    lda #255
    sta $2121
    lda clock
    and #32
    beq :+
    lda #$9f
    sta $2122
    lda #$17
    bra :++
:   lda #$ff
    sta $2122
    lda #$7f
:   sta $2122
    lda #15
    sta $2100
    ldx #150
:   dex
    bne :-
    rts
@course:
    lda sector
    cmp loaded
    beq @same
    sta loaded
    jsr load_course
@same:
    ldx scroll
    stx $4312
    lda bend
    lsr
    clc
    adc #4
    sta $210f
    stz $210f
    stz $2102
    stz $2103
    ldx #$0400
    stx $4300
    ldx #oam
    stx $4302
    stz $4304
    ldx #544
    stx $4305
    lda #1
    sta $420b
    ldx #$5c00
    stx $2116
    ldx #$1801
    stx $4300
    ldx #hud
    stx $4302
    ldx #1792
    stx $4305
    sta $420b
    stz $2121
    ldx #$2200
    stx $4300
    ldx palette
    stx $4302
    ldx #512
    stx $4305
    sta $420b
    lda #32
    sta $2121
    ldx stripe
    stx $4302
    ldx #32
    stx $4305
    lda #1
    sta $420b
    lda #2
    sta $420c
    lda #15
    sta $2100
    rts

; Stage graphics occupy separate LoROM banks. Replace them with
; forced blank active, then resume display on a vblank boundary.
load_course:
    lda #$80
    sta $2100
    lda #9
    sta $2105
    lda #$50
    sta $2107
    lda #$17
    sta $212c
    ldx #$1801
    stx $4300
    upload font, end_font-font, $4000
    lda sector
    jeq @coast
    cmp #1
    beq @pass
    upload city, 31776, 0
    upload city_data, 6144, $5000
    upload city_data+6144, 16384, $6000
    jmp @wait
@pass:
    upload peaks, 31776, 0
    upload peak_data, 6144, $5000
    upload peak_data+6144, 16384, $6000
    bra @wait
@coast:
    upload bay, 31776, 0
    upload bay_data, 6144, $5000
    upload bay_data+6144, 16384, $6000
@wait:
    wai
    rts

; Boot the SPC700 through its standard IPL byte handshake.
sound_init:
    ldx #$bbaa
:   cpx $2140
    bne :-
    ldx #$0200
    stx $2142
    lda #1
    sta $2141
    lda #$cc
    sta $2140
:   cmp $2140
    bne :-
    ldx #0
:   lda f:spc,x
    sta $2141
    txa
    sta $2140
:   cmp $2140
    bne :-
    inx
    cpx #spc_end-spc
    bne :--
    ldy #$0200
    sty $2142
    stz $2141
    txa
    inc
    inc
    sta $2140
    rts

.a16
start:
    ldx #$54
:   stz $00,x
    dex
    dex
    cpx #$08
    bcs :-
    stz poles
    lda #ready
    sta mode
    lda #150
    sta banner
    lda #22
    sta seconds
    lda #60
    sta ticks
    lda #128
    sta player
    lda #80
    sta nitro
    lda #3200
    sta dist
    lda #9200
    sta dist+2
    lda #14600
    sta dist+4
    lda #1
    sta lane+2
    inc
    sta lane+4
    rts

update:
    lda pressed
    bit #$2000
    beq :+
    lda muted
    eor #1
    sta muted
:   lda pressed
    bit #$1000
    beq @continue
    lda mode
    cmp #race
    bne :+
    inc mode
    rts
:   cmp #paused
    bne :+
    dec mode
    rts
:   cmp #ready
    bne start
@continue:
    lda mode
    cmp #paused
    beq @return
    inc clock
    lda mode
    beq @return
    cmp #ready
    bne @playing
    dec banner
    bne @return
    inc mode
    lda #40
    sta banner
@return:
    rts
@playing:
    cmp #race
    bne @return
    lda banner
    beq :+
    dec banner
:   lda crash
    beq :+
    dec crash
:   jsr drive
    jsr advance
    jsr traffic
    lda miles
    cmp #768
    bcc @time
    stz miles
    inc sector
    lda sector
    cmp #3
    bcc @checkpoint
    dec sector
    lda #767
    sta miles
    lda #won
    sta mode
    stz boost
    stz crash
    lda seconds
    cmp best
    bcc @return
    sta best
    rts
@checkpoint:
    lda seconds
    clc
    adc #18
    sta seconds
    lda #90
    sta banner
@time:
    dec ticks
    bne @return
    lda #60
    sta ticks
    dec seconds
    bne @return
    lda #lost
    sta mode
    stz boost
    stz crash
    rts

drive:
    stz boost
    lda pad
    bit #$00c0               ; X or A brakes
    bne @brake
    bit #$4000               ; Y burns boost
    beq @gas
    lda nitro
    beq @gas
    lda crash
    cmp #35
    bcs @gas
    dec nitro
    inc boost
    lda speed
    clc
    adc #5
    cmp #256
    bcc @set
    lda #255
    bra @set
@gas:
    lda pad
    bit #$8800               ; B or up
    beq @coast
    lda speed
    cmp #196
    beq @set
    bcs @coast
    inc
    inc
    bra @set
@brake:
    lda speed
    sec
    sbc #4
    bra @clamp
@coast:
    lda speed
    dec
@clamp:
    bpl @set
    lda #0
@set:
    sta speed
    cmp #0                    ; STA preserves Z from the speed limit comparison
    beq @return
    cmp #96
    bcc @steer
    ; Positive bends pull the driver toward the left shoulder.
    lda drift
    clc
    adc #56
    sec
    sbc bend
    sta drift
    cmp #80
    bmi @negative
    inc player
    sbc #80
    sta drift
    bra @steer
@negative:
    cmp #$ffb0
    bpl @steer
    dec player
    clc
    adc #80
    sta drift
@steer:
    lda pad
    bit #$0200
    beq :+
    dec player
    dec player
:   bit #$0100
    beq :+
    inc player
    inc player
:   lda player
    cmp #28
    bcs :+
    lda #28
:   cmp #229
    bcc :+
    lda #228
:   sta player
    cmp #42
    bcc @dirt
    cmp #215
    bcc @return
@dirt:
    lda speed
    cmp #88
    bcc @return
    sbc #7
    sta speed
@return:
    rts

advance:
    lda fraction
    clc
    adc speed
    cmp #256
    bcc :+
    inc miles
    and #255
:   sta fraction
    lda mode
    bne :+
    lda miles
    cmp #768
    bcc :+
    stz miles
:   lda phase
    clc
    adc speed
    cmp #2048
    bcc :+
    sbc #2048
:   sta phase
    lda speed
    lsr
    sta radius
    lda poles
    sec
    sbc radius
    and #$3fff
    sta poles
    rts

traffic:
    ldx #4
@next:
    lda dist,x
    clc
    adc pace,x
    sec
    sbc speed
    bmi @pass
    cmp #16384
    bcc :+
    lda #16383
:   sta dist,x
    cmp #1024
    bcs @skip
    lda mode
    cmp #race
    bne @skip
    lda crash
    bne @skip
    lda lane,x
    asl
    tay
    lda player
    sec
    sbc lane_x,y
    clc
    adc #37
    cmp #75
    bcs @skip
    lda #52
    sta crash
    lda #32
    sta speed
    stz boost
    bra @spawn
@pass:
    inc passed
    lda nitro
    clc
    adc #16
    cmp #101
    bcc :+
    lda #100
:   sta nitro
@spawn:
    lda #16383
    sta dist,x
    ; Change lanes only on re-entry at the horizon.
    inc cycle
    lda cycle
    and #15
    tay
    lda pattern,y
    and #255
    sta lane,x
@skip:
    dex
    dex
    bpl @next
    rts
pace: .word 100, 115, 107
lane_x: .word 68, 128, 188
pattern: .byte 2,0,1,0,2,1,1,2,0,2,1,0,1,2,0,1

render:
    lda sector
    asl
    tax
    lda palettes,x
    sta palette
    lda courses,x
    clc
    adc miles
    tax
    lda curves,x
    and #255
    sta bend
    asl
    tax
    lda hdma,x
    sta scroll
    lda sector
    xba
    lsr
    sta stripe
    lda phase
    lsr
    lsr
    lsr
    lsr
    and #$ffe0
    clc
    adc stripe
    adc #road
    sta stripe
    jsr mix
    lda mode
    bne :+
    rts
:   jsr sprites
    jmp overlay

mix:
    lda mode
    cmp #paused
    beq @silence
    ; Eleven video frames per eighth note, alternating 6 and 5
    ; frames per sixteenth. The SPC plays one 32-byte row at a time.
    lda song_timer
    beq @step
    dec song_timer
    bra @ports
@step:
    lda song_row
    clc
    adc #32
    and #$3fff
    sta song_row
    and #32
    beq :+
    lda #1
:   clc
    adc #4
    sta song_timer
@ports:
    lda muted
    beq @sound
@silence:
    lda #$0080
    sta $2142
    rts
@sound:
    lda speed
    lsr
    lsr
    clc
    adc #20
    ldx mode
    beq @quiet
    ldx crash
    cpx #46
    bcc :+
    ora #$100
:   sta $2142
    bra @send
@quiet:
    stz $2142
@send:
    lda song_row
    clc
    adc #$1000
    sta $2140
    rts

; Smallest and largest objects share a 32-pixel cell, bottom aligned.
; All X positions refer to the centre, all depths to the tyre contact.
sprites:
    ldx #510
    lda #$00e0
:   sta oam-1,x
    dex
    dex
    dex
    dex
    bpl :-
    ldx #30
    lda #$aaaa
:   sta oam+512,x
    dex
    dex
    bpl :-
    ldy #0
    ; Lean the car into turns. Retain the last pose for a few frames
    ; after releasing the stick, to keep small corrections readable.
    lda mode
    cmp #race
    bne @straight
    lda pad
    and #$0300
    beq @settle
    sta facing
    lda #5
    sta lean
    bra @pose
@settle:
    lda lean
    beq @straight
    dec lean
    bra @pose
@straight:
    stz facing
@pose:
    lda #$3000
    sta shade
    lda pad
    bit #$00c0
    beq :+
    lda #$3a00
    sta shade
:   lda crash
    and #4
    beq :+
    lda #$3200
    sta shade
:   lda #108
    sta depth
    lda facing
    beq :+
    cmp #$0100
    beq @right
    lda #$400c
    bra :+
@right:
    lda #8
:   ora shade
    sta attr
    lda player
    sec
    sbc #16
    jsr put
    lda attr
    eor #4
    sta attr
    lda player
    clc
    adc #16
    jsr put
    lda crash
    cmp #25
    bcs @smoke
    lda player
    cmp #42
    bcc @smoke
    cmp #215
    bcs @smoke
    lda boost
    beq @rivals
    lda clock
    and #2
    asl
    ora #$30c0
    sta attr
    lda #131
    sta depth
    bra @jets
@smoke:
    lda clock
    and #4
    ora #$30c8
    sta attr
    lda #124
    sta depth
@jets:
    lda player
    sec
    sbc #16
    jsr put
    lda player
    clc
    adc #16
    jsr put
@rivals:
    ldx #0
@car:
    lda dist,x
    jsr project
    lda size_id
    clc
    adc #$3240
    sta attr
    txa
    xba
    clc
    adc attr
    sta attr
    lda lane,x
    beq @left
    cmp #1
    beq @middle
    lda center
    clc
    adc radius
    bra @draw
@left:
    lda center
    sec
    sbc radius
    bra @draw
@middle:
    lda center
@draw:
    jsr put
    inx
    inx
    cpx #6
    bne @car
    ldx #0
@edges:
    lda poles
    clc
    adc spacing,x
    and #$3fff
    jsr project
    lda depth
    clc
    adc #20
    sta radius
    ; Trees occupy two cells at close range. Keep their angular size
    ; proportional to their position on the verge.
    phx
    ldx depth
    lda heights,x
    and #255
    sta size_id
    plx
    ora #$3900
    sta attr
    cpx #6
    bcc @trees
    lda depth
    lsr
    lsr
    lsr
    and #12
    ora #$39c0
    sta attr
    ; Put the chevron on the outside of the approaching turn.
    lda bend
    cmp #56
    bcs @left_sign
    lda attr
    ora #$4000
    sta attr
    lda center
    clc
    adc radius
    jsr put
    bra @next
@left_sign:
    lda center
    sec
    sbc radius
    jsr put
    bra @next
@trees:
    lda center
    sec
    sbc radius
    jsr prop
    lda attr
    ora #$4000
    sta attr
    lda center
    clc
    adc radius
    jsr prop
@next:
    inx
    inx
    cpx #8
    bne @edges
    rts
spacing: .word 0, 5450, 10900, 3100

prop:
    sta sprite_x
    jsr put
    lda size_id
    cmp #$40
    bcc @done
    lda depth
    sec
    sbc #32
    sta depth
    lda attr
    clc
    adc #$40
    sta attr
    lda sprite_x
    jsr put
    lda attr
    sec
    sbc #$40
    sta attr
    lda depth
    clc
    adc #32
    sta depth
@done:
    rts

project:
    phx
    lsr
    lsr
    lsr
    lsr
    lsr
    lsr
    tax
    lda depths,x
    and #255
    sta depth
    lsr
    clc
    adc #6
    sta radius
    lda depth
    lsr
    lsr
    and #$1c
    cmp #16
    bcc :+
    adc #47
:   sta size_id
    lda depth
    asl
    clc
    adc scroll
    tax
    lda #128
    sec
    sbc f:$030004,x
    sta center
    plx
    rts

put:
    sec
    sbc #16
    cmp #$ffe0
    bcs @negative
    cmp #256
    bcs @done
    bra @write
@negative:
    phx
    pha
    tya
    lsr
    lsr
    and #3
    tax
    lda masks,x
    and #255
    sta object_x
    tya
    lsr
    lsr
    lsr
    lsr
    tax
    lda oam+512,x
    ora object_x
    sta oam+512,x
    pla
    plx
@write:
    sta oam,y
    lda depth
    clc
    adc #63
    sta oam+1,y
    lda attr
    sta oam+2,y
    iny
    iny
    iny
    iny
@done:
    rts
masks: .byte 1,4,16,64

; UI strings are also tile numbers. Each entry has BG3 priority set.
.macro label col, row, pal, string
    .local data, skip
    bra skip
data: .byte string,0
skip:
    ldy #$2000+pal*$400
    ldx #data
    lda #hud+64*row+2*col
    jsr write
.endmacro

write:
    sty text_color
    tay
:   lda $0000,x
    and #255
    beq :+
    ora text_color
    sta $0000,y
    iny
    iny
    inx
    bra :-
:   rts

; Enlarge the last n digits written by number, right to left.
large:
    lda hud,x
    and #15
    asl
    clc
    adc #128
    ora shade
    sta hud,y
    inc
    sta hud+2,y
    clc
    adc #19
    sta hud+64,y
    inc
    sta hud+66,y
    dey
    dey
    dey
    dey
    dex
    dex
    dec digits
    bne large
    rts

number:
    ldy #$2030
:   cmp #100
    bcc :+
    sbc #100
    iny
    bra :-
:   pha
    tya
    sta hud,x
    pla
    ldy #$2030
:   cmp #10
    bcc :+
    sbc #10
    iny
    bra :-
:   pha
    tya
    sta hud+2,x
    pla
    ora #$2030
    sta hud+4,x
    rts

overlay:
    ldx #1790
    lda #0
:   sta hud,x
    dex
    dex
    bpl :-
    label 1, 1, 1, "TIME"
    label 12, 1, 0, "STAGE  /3"
    label 27, 3, 0, "KM/H"
    lda sector
    clc
    adc #$2431
    sta hud+64+2*18
    lda #$2008
    sta hud+64+2*10
    sta hud+64+2*21
    ; Convert into an off-screen scratch row, then expand the digits.
    ldx #1792
    lda seconds
    jsr number
    lda seconds
    cmp #6
    bcs :+
    lda #$2800
    bra :++
:   lda #$2400
:   sta shade
    lda #2
    sta digits
    ldx #1796
    ldy #128+2*3
    jsr large
    ldx #1792
    lda speed
    jsr number
    lda #$2000
    sta shade
    lda #3
    sta digits
    ldx #1796
    ldy #64+2*29
    jsr large
    label 1, 26, 3, "N2O"
    ldx #0
    lda nitro
:   cmp #20
    bcc ui_empty
    sbc #20
    pha
    lda #$2c03
    bra ui_bar
ui_empty:
    pea 0
    cmp #0
    beq ui_empty_cell
    lsr
    lsr
    clc
    adc #$2c09
    cmp #$2c0d
    bcc ui_bar
    lda #$2c03
    bra ui_bar
ui_empty_cell:
    lda #$2c02
ui_bar:
    sta hud+64*26+2*5,x
    pla
    inx
    inx
    cpx #10
    bne :-
    ; Route progress, 12 cells with three fill levels each.
    lda miles
    lsr
    lsr
    lsr
    lsr
    lsr
    lsr
    sta digits
    asl
    clc
    adc digits
    ldx #0
:   cmp #3
    bcc ui_partial
    sbc #3
    pha
    lda #$2c07
    bra ui_route
ui_partial:
    clc
    adc #$2c04
    tay
    pea 0
    tya
ui_route:
    sta hud+64*2+20,x
    pla
    inx
    inx
    cpx #24
    bne :-
    lda mode
    cmp #paused
    bne :+
    label 10, 13, 1, "   PAUSED   "
    label 8, 15, 0, " START TO RESUME "
    rts
:   cmp #ready
    bne ui_check
    label 9, 13, 1, "  CORAL BAY   "
    lda banner
    cmp #101
    bcs ui_three
    cmp #51
    bcs ui_two
    label 14, 15, 0, " 1  "
    rts
ui_two:
    label 14, 15, 0, " 2  "
    rts
ui_three:
    label 14, 15, 0, " 3  "
    rts
ui_check:
    cmp #won
    jne ui_loss
    label 8, 11, 1, "  COAST CLEARED "
    lda #$2008
    sta hud+64*11+2*8
    sta hud+64*11+2*23
    label 8, 13, 0, "  PASSES        "
    ldx #64*13+2*19
    lda passed
    jsr number
    label 8, 14, 0, "  RECORD      S "
    ldx #64*14+2*19
    lda best
    jsr number
    label 8, 16, 0, " START TO RETRY "
    rts
ui_loss:
    cmp #lost
    bne ui_running
    label 9, 12, 2, "  TIME IS UP  "
    label 9, 14, 1, " PASSES       "
    ldx #64*14+2*18
    lda passed
    jsr number
    label 8, 16, 0, " START TO RETRY "
    rts
ui_running:
    lda banner
    beq ui_feedback
    lda sector
    beq :+
    cmp #1
    bne ui_city
    label 7, 13, 1, " SUMMIT PASS +18S "
    rts
ui_city:
    label 7, 13, 1, " NEON HARBOR +18S "
    rts
:   label 13, 13, 1, " GO!  "
    rts
ui_feedback:
    lda crash
    cmp #24
    bcc :+
    label 12, 6, 2, " CRASH! "
    rts
:   lda player
    cmp #42
    bcc ui_off
    cmp #215
    bcs ui_off
    lda boost
    beq ui_done
    label 12, 6, 3, " BOOST! "
ui_done:
    rts
ui_off:
    label 11, 6, 1, " OFF ROAD "
    rts

courses: .word 0,768,1536
palettes: .word pal0, pal1, pal2
hdma:
.repeat 113, i
    .word $8000+262*i
.endrepeat
pal0: .incbin "pal0.bin"
pal1: .incbin "pal1.bin"
pal2: .incbin "pal2.bin"
road: .incbin "road.bin"
heights: .incbin "heights.bin"
depths: .incbin "tables.bin"
curves = depths + 256
.segment "AUDIO"
spc: .incbin "spc.bin"
spc_end:

.segment "SCENE"
bay: .incbin "view0.bin"
.segment "PASS"
peaks: .incbin "view1.bin"
.segment "HARBOR"
city: .incbin "view2.bin"
.segment "SPRITES"
bay_data: .incbin "map0.bin"
.incbin "cars0.bin"
font: .incbin "ui.bin"
end_font:
.segment "FIR"
peak_data: .incbin "map1.bin"
.incbin "cars1.bin"
.segment "NIGHT"
city_data: .incbin "map2.bin"
.incbin "cars2.bin"
.segment "TITLEA"
title_a: .incbin "title.bin",0,32768
.segment "TITLEB"
title_b: .incbin "title.bin",32768
.segment "BENDS"
.incbin "bends.bin"

.segment "HEADER"
.byte "CORAL RUSH           "
.byte $20,0,9,0,1,$33,0
.word $ffff,0
.word 0,0,reset,reset,reset,nmi,0,reset
.word 0,0,reset,0,reset,nmi,reset,reset
