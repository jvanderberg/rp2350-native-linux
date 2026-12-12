// SPDX-License-Identifier: GPL-2.0
/*
 * RP2350 USB keyboards, mice and pads, run by core 1: with setup's "USB
 * port: keyboards" the board's USB port is a host on core 1
 * (boot/src/usb_host.rs, through hubs too), and each keyboard's and mouse's
 * boot-protocol reports come here through the I/O area's keyboard ring
 * (rp2350-io.h), with a doorbell. The keyboards' become one input device's
 * key events (the HID boot report as usbkbd.c reads it, and its keycode
 * table), for the VT's keyboard and evdev alike; the LEDs go back the other
 * way, to every keyboard. The mice's become a second input device's buttons
 * and motion (as usbmouse.c reads them), for evdev: glassterm reads it.
 *
 * Each joystick or gamepad is an input device of its own, made when core 1
 * says what it has and gone with it, for evdev and joydev (/dev/input/jsN).
 * Its axes and buttons are what hid-input makes of the same HID report:
 * core 1 names each axis's ABS_* code and scales it to -32768..32767;
 * buttons from BTN_GAMEPAD (a Gamepad) or BTN_JOYSTICK (a Joystick), past
 * the 16th from BTN_TRIGGER_HAPPY; the hat or D-pad as ABS_HAT0X and
 * ABS_HAT0Y. The ring is read in the interrupt's thread, since making and
 * removing an input device sleeps.
 */

#include <linux/bitops.h>
#include <linux/input.h>
#include <linux/interrupt.h>
#include <linux/io.h>
#include <linux/module.h>
#include <linux/of.h>
#include <linux/platform_device.h>
#include <linux/string.h>

#include "rp2350-io.h"

/* keyboards core 1 numbers 1 to this */
#define KBD_MAX		8

/* buttons a pad may have (core 1's hid::PAD_BUTTONS) */
#define PAD_BUTTONS	32

/* HID usage (boot report) to key code: usbkbd.c's table */
static const unsigned char kbd_keycode[256] = {
	  0,  0,  0,  0, 30, 48, 46, 32, 18, 33, 34, 35, 23, 36, 37, 38,
	 50, 49, 24, 25, 16, 19, 31, 20, 22, 47, 17, 45, 21, 44,  2,  3,
	  4,  5,  6,  7,  8,  9, 10, 11, 28,  1, 14, 15, 57, 12, 13, 26,
	 27, 43, 43, 39, 40, 41, 51, 52, 53, 58, 59, 60, 61, 62, 63, 64,
	 65, 66, 67, 68, 87, 88, 99, 70,119,110,102,104,111,107,109,106,
	105,108,103, 69, 98, 55, 74, 78, 96, 79, 80, 81, 75, 76, 77, 71,
	 72, 73, 82, 83, 86,127,116,117,183,184,185,186,187,188,189,190,
	191,192,193,194,134,138,130,132,128,129,131,137,133,135,136,113,
	115,114,  0,  0,  0,121,  0, 89, 93,124, 92, 94, 95,  0,  0,  0,
	122,123, 90, 91, 85,  0,  0,  0,  0,  0,  0,  0,  0,  0,  0,  0,
	  0,  0,  0,  0,  0,  0,  0,  0,  0,  0,  0,  0,  0,  0,  0,  0,
	  0,  0,  0,  0,  0,  0,  0,  0,  0,  0,  0,  0,  0,  0,  0,  0,
	  0,  0,  0,  0,  0,  0,  0,  0,  0,  0,  0,  0,  0,  0,  0,  0,
	  0,  0,  0,  0,  0,  0,  0,  0,  0,  0,  0,  0,  0,  0,  0,  0,
	 29, 42, 56,125, 97, 54,100,126,164,166,165,163,161,115,114,113,
	150,158,159,128,136,177,178,176,142,152,173,140
};

/* the boot mouse report's buttons, from bit 0 */
static const unsigned short mouse_btn[5] = { BTN_LEFT, BTN_RIGHT, BTN_MIDDLE, BTN_SIDE, BTN_EXTRA };

struct rpkbd_pad {
	struct input_dev *dev;
	/* each axis's ABS_* code (0xff: none) */
	u8 codes[RPIO_PAD_AXES];
	u8 nbuttons;
	bool gamepad;
	bool hat;
	char name[32];
	char phys[24];
};

struct rpkbd {
	struct device *dev;
	void __iomem *io;
	struct input_dev *input;
	struct input_dev *mouse;
	/* each keyboard's last report */
	u8 old[KBD_MAX + 1][8];
	/* each mouse's buttons */
	u8 buttons[KBD_MAX + 1];
	/* each joystick or gamepad */
	struct rpkbd_pad pad[KBD_MAX + 1];
};

/* one keyboard's report: what changed since its last */
static void rpkbd_report(struct rpkbd *k, unsigned int kbd, const u8 *new)
{
	u8 *old = k->old[kbd];
	int i;

	for (i = 0; i < 8; i++)
		input_report_key(k->input, kbd_keycode[i + 224], (new[0] >> i) & 1);
	for (i = 2; i < 8; i++) {
		/* 0-3: none, roll-over and other errors */
		if (old[i] > 3 && !memchr(new + 2, old[i], 6) && kbd_keycode[old[i]])
			input_report_key(k->input, kbd_keycode[old[i]], 0);
		if (new[i] > 3 && !memchr(old + 2, new[i], 6) && kbd_keycode[new[i]])
			input_report_key(k->input, kbd_keycode[new[i]], 1);
	}
	input_sync(k->input);
	memcpy(old, new, 8);
}

/* one mouse's report; buttons are held while any mouse holds them */
static void rpkbd_mouse(struct rpkbd *k, unsigned int id, const u8 *r)
{
	u8 all = 0;
	int i;

	k->buttons[id] = r[0];
	for (i = 1; i <= KBD_MAX; i++)
		all |= k->buttons[i];
	for (i = 0; i < ARRAY_SIZE(mouse_btn); i++)
		input_report_key(k->mouse, mouse_btn[i], (all >> i) & 1);
	input_report_rel(k->mouse, REL_X, (s8)r[1]);
	input_report_rel(k->mouse, REL_Y, (s8)r[2]);
	input_report_rel(k->mouse, REL_WHEEL, (s8)r[3]);
	input_sync(k->mouse);
}

/* pad `id`'s input device goes (it went away, or says hello again) */
static void rpkbd_pad_gone(struct rpkbd *k, unsigned int id)
{
	struct rpkbd_pad *p = &k->pad[id];

	if (p->dev) {
		input_unregister_device(p->dev);
		p->dev = NULL;
	}
}

/* the key code of a pad's button n (from 0), as hid-input gives it */
static unsigned int rpkbd_pad_button(const struct rpkbd_pad *p, unsigned int n)
{
	if (n >= 16)
		return BTN_TRIGGER_HAPPY + n - 16;
	return (p->gamepad ? BTN_GAMEPAD : BTN_JOYSTICK) + n;
}

/* a pad's hello, what it has: `w` the slot's first word, `b` its bytes */
static void rpkbd_pad_hello(struct rpkbd *k, unsigned int id, u32 w, const u8 *b)
{
	struct rpkbd_pad *p = &k->pad[id];
	u16 vendor = w >> 16, product = b[10] | b[11] << 8;
	struct input_dev *dev;
	unsigned int i, axes = 0;

	rpkbd_pad_gone(k, id);
	memcpy(p->codes, b, RPIO_PAD_AXES);
	p->nbuttons = min_t(unsigned int, b[8], PAD_BUTTONS);
	p->gamepad = b[9] & RPIO_PAD_GAMEPAD;
	p->hat = b[9] & RPIO_PAD_HAT;
	snprintf(p->name, sizeof(p->name), "USB %s %04x:%04x",
		 p->gamepad ? "Gamepad" : "Joystick", vendor, product);
	snprintf(p->phys, sizeof(p->phys), "rp2350-kbd/pad%u", id);

	dev = input_allocate_device();
	if (!dev)
		return;
	dev->name = p->name;
	dev->phys = p->phys;
	dev->id.bustype = BUS_USB;
	dev->id.vendor = vendor;
	dev->id.product = product;
	dev->id.version = 0x0100;
	dev->dev.parent = k->dev;
	for (i = 0; i < RPIO_PAD_AXES; i++) {
		if (p->codes[i] > ABS_MAX)
			continue;
		/* hid-input's fuzz and flat for a joystick's axes */
		input_set_abs_params(dev, p->codes[i], -32768, 32767, 255, 4095);
		axes++;
	}
	if (p->hat) {
		input_set_abs_params(dev, ABS_HAT0X, -1, 1, 0, 0);
		input_set_abs_params(dev, ABS_HAT0Y, -1, 1, 0, 0);
	}
	for (i = 0; i < p->nbuttons; i++)
		input_set_capability(dev, EV_KEY, rpkbd_pad_button(p, i));
	if (input_register_device(dev)) {
		input_free_device(dev);
		return;
	}
	p->dev = dev;
	dev_info(k->dev, "%s: %u axes, %u buttons%s\n", p->name, axes, p->nbuttons,
		 p->hat ? ", a hat" : "");
}

/* one axis of a pad, if it has it */
static void rpkbd_pad_axis(struct rpkbd_pad *p, unsigned int i, const u8 *b)
{
	if (p->codes[i] <= ABS_MAX)
		input_report_abs(p->dev, p->codes[i], (s16)(b[0] | b[1] << 8));
}

/* a pad's axes 0-5 (`kind` RPIO_KBD_PAD_AXES), or its buttons, axes 6 and 7
 * and hat (RPIO_KBD_PAD_KEYS) */
static void rpkbd_pad(struct rpkbd *k, unsigned int id, unsigned int kind, const u8 *b)
{
	struct rpkbd_pad *p = &k->pad[id];
	unsigned int i;
	u32 buttons;

	if (!p->dev)
		return;
	if (kind == RPIO_KBD_PAD_AXES) {
		for (i = 0; i < 6; i++)
			rpkbd_pad_axis(p, i, b + 2 * i);
	} else {
		buttons = b[0] | b[1] << 8 | b[2] << 16 | (u32)b[3] << 24;
		for (i = 0; i < p->nbuttons; i++)
			input_report_key(p->dev, rpkbd_pad_button(p, i), (buttons >> i) & 1);
		rpkbd_pad_axis(p, 6, b + 4);
		rpkbd_pad_axis(p, 7, b + 6);
		if (p->hat) {
			input_report_abs(p->dev, ABS_HAT0X, (s8)b[8]);
			input_report_abs(p->dev, ABS_HAT0Y, (s8)b[9]);
		}
	}
	input_sync(p->dev);
}

/* the doorbell: the ring is read in the thread */
static irqreturn_t rpkbd_irq(int irq, void *data)
{
	if (!rpio_take_bell(RPIO_BELL_KBD))
		return IRQ_NONE;
	return IRQ_WAKE_THREAD;
}

static irqreturn_t rpkbd_thread(int irq, void *data)
{
	static const u8 none[8];
	struct rpkbd *k = data;
	u32 head, tail;

	head = readl(k->io + RPIO_KBD_HEAD);
	tail = readl(k->io + RPIO_KBD_TAIL);
	rpio_rmb();
	while (head != tail) {
		void __iomem *slot = k->io + RPIO_KBD_RING + (head % RPIO_KBD_SLOTS) * RPIO_KBD_SLOT;
		u32 w = readl(slot);
		unsigned int kbd = w & 0xff, kind = w >> 8 & 0xff;
		__le32 v[3] = {
			cpu_to_le32(readl(slot + 4)),
			cpu_to_le32(readl(slot + 8)),
			cpu_to_le32(readl(slot + 12)),
		};
		u8 b[12];

		memcpy(b, v, sizeof(b));
		if (kbd < 1 || kbd > KBD_MAX) {
			/* not ours */
		} else if (kind == RPIO_KBD_MOUSE) {
			rpkbd_mouse(k, kbd, b);
		} else if (kind == RPIO_KBD_PAD_HELLO) {
			rpkbd_pad_hello(k, kbd, w, b);
		} else if (kind == RPIO_KBD_PAD_AXES || kind == RPIO_KBD_PAD_KEYS) {
			rpkbd_pad(k, kbd, kind, b);
		} else if (kind == RPIO_KBD_GONE) {
			rpkbd_report(k, kbd, none);
			if (k->buttons[kbd])
				rpkbd_mouse(k, kbd, none);
			rpkbd_pad_gone(k, kbd);
		} else if (kind == RPIO_KBD_REPORT) {
			rpkbd_report(k, kbd, b);
		}
		head++;
		if (head == tail) {
			/* what came while these were read */
			rpio_mb();
			writel(head, k->io + RPIO_KBD_HEAD);
			tail = readl(k->io + RPIO_KBD_TAIL);
			rpio_rmb();
		}
	}
	rpio_mb();
	writel(head, k->io + RPIO_KBD_HEAD);
	return IRQ_HANDLED;
}

/* the LEDs, for core 1 to send to the keyboards (the boot output report) */
static int rpkbd_event(struct input_dev *dev, unsigned int type, unsigned int code, int value)
{
	struct rpkbd *k = input_get_drvdata(dev);

	if (type != EV_LED)
		return -1;
	writel(!!test_bit(LED_KANA, dev->led) << 4 | !!test_bit(LED_COMPOSE, dev->led) << 3 |
	       !!test_bit(LED_SCROLLL, dev->led) << 2 | !!test_bit(LED_CAPSL, dev->led) << 1 |
	       !!test_bit(LED_NUML, dev->led), k->io + RPIO_KBD_LEDS);
	return 0;
}

/* usb_devices: what core 1 enumerated on the USB port, a line each:
 * "ADDR VID:PID CLASS/SUB/PROTO configs N ifaces N [CLASS ...] [low]" */
static ssize_t usb_devices_show(struct device *dev, struct device_attribute *attr, char *buf)
{
	struct rpkbd *k = dev_get_drvdata(dev);
	ssize_t n = 0;
	u32 i, j, done;

	for (i = 0; i < RPIO_USB_DEVS_N; i++) {
		void __iomem *e = k->io + RPIO_USB_DEVS + i * RPIO_USB_DEV;
		u32 id = readl(e), cls = readl(e + 4), cfg = readl(e + 8), ifc = readl(e + 12);
		unsigned int nif = cfg >> 8 & 0xff;

		if (!(cls & 0xff))
			continue;
		n += sysfs_emit_at(buf, n, "%u %04x:%04x %02x/%02x/%02x configs %u ifaces %u",
				   cls & 0xff, id & 0xffff, id >> 16, cls >> 8 & 0xff,
				   cls >> 16 & 0xff, cls >> 24, cfg & 0xff, nif);
		for (j = 0; j < 4 && j < nif; j++)
			n += sysfs_emit_at(buf, n, " %02x", ifc >> (8 * j) & 0xff);
		n += sysfs_emit_at(buf, n, "%s\n", cfg >> 16 & 1 ? " low" : "");
	}
	/* the last devices plugged in on hubs' ports, oldest first */
	done = readl(k->io + RPIO_USB_PORTS_DONE);
	for (i = done > RPIO_USB_PORTS_N ? done - RPIO_USB_PORTS_N : 0; i < done; i++) {
		void __iomem *e = k->io + RPIO_USB_PORTS + (i % RPIO_USB_PORTS_N) * 8;
		u32 w = readl(e);

		n += sysfs_emit_at(buf, n, "port hub %u port %u outcome %02x status %04x\n",
				   w & 0xff, w >> 8 & 0xff, w >> 16 & 0xff, readl(e + 4) & 0xffff);
	}
	return n;
}
static DEVICE_ATTR_RO(usb_devices);

static struct attribute *rpkbd_attrs[] = { &dev_attr_usb_devices.attr, NULL };
ATTRIBUTE_GROUPS(rpkbd);

static int rpkbd_probe(struct platform_device *pdev)
{
	struct resource *res = platform_get_resource(pdev, IORESOURCE_MEM, 0);
	struct rpkbd *k;
	int irq, i, ret;

	if (!res)
		return -EINVAL;
	k = devm_kzalloc(&pdev->dev, sizeof(*k), GFP_KERNEL);
	if (!k)
		return -ENOMEM;
	k->dev = &pdev->dev;
	platform_set_drvdata(pdev, k);
	k->io = devm_ioremap(&pdev->dev, res->start, resource_size(res));
	if (!k->io)
		return -ENOMEM;
	if (readl(k->io) != RPIO_MAGIC)
		return -ENODEV;
	irq = platform_get_irq(pdev, 0);
	if (irq < 0)
		return irq;

	k->input = devm_input_allocate_device(&pdev->dev);
	if (!k->input)
		return -ENOMEM;
	k->input->name = "RP2350 USB keyboards";
	k->input->phys = "rp2350-kbd/input0";
	k->input->id.bustype = BUS_HOST;
	k->input->evbit[0] = BIT_MASK(EV_KEY) | BIT_MASK(EV_LED) | BIT_MASK(EV_REP);
	k->input->ledbit[0] = BIT_MASK(LED_NUML) | BIT_MASK(LED_CAPSL) | BIT_MASK(LED_SCROLLL) |
			      BIT_MASK(LED_COMPOSE) | BIT_MASK(LED_KANA);
	for (i = 0; i < 256; i++)
		if (kbd_keycode[i])
			set_bit(kbd_keycode[i], k->input->keybit);
	k->input->event = rpkbd_event;
	input_set_drvdata(k->input, k);

	k->mouse = devm_input_allocate_device(&pdev->dev);
	if (!k->mouse)
		return -ENOMEM;
	k->mouse->name = "RP2350 USB mice";
	k->mouse->phys = "rp2350-kbd/input1";
	k->mouse->id.bustype = BUS_HOST;
	k->mouse->evbit[0] = BIT_MASK(EV_KEY) | BIT_MASK(EV_REL);
	for (i = 0; i < ARRAY_SIZE(mouse_btn); i++)
		set_bit(mouse_btn[i], k->mouse->keybit);
	k->mouse->relbit[0] = BIT_MASK(REL_X) | BIT_MASK(REL_Y) | BIT_MASK(REL_WHEEL);

	/* what core 1 queued before Linux was here is old (a pad's hello it
	 * sends again once RPIO_KBD_PADS is set, below) */
	writel(readl(k->io + RPIO_KBD_TAIL), k->io + RPIO_KBD_HEAD);
	writel(0, k->io + RPIO_KBD_LEDS);
	ret = input_register_device(k->input);
	if (ret)
		return ret;
	ret = input_register_device(k->mouse);
	if (ret)
		return ret;
	/* no IRQF_ONESHOT: the bell is taken in rpkbd_irq, and the line is
	 * shared with rp2350-net and rp2350-sd */
	ret = devm_request_threaded_irq(&pdev->dev, irq, rpkbd_irq, rpkbd_thread, IRQF_SHARED,
					"rp2350-kbd", k);
	if (ret)
		return ret;
	rpio_mb();
	writel(1, k->io + RPIO_KBD_PADS);
	dev_info(&pdev->dev, "USB keyboards, mice and pads through core 1 (%u keyboards attached)\n",
		 readl(k->io + RPIO_KBD_ATTACHED));
	return 0;
}

static const struct of_device_id rpkbd_of_match[] = {
	{ .compatible = "raspberrypi,rp2350-kbd" },
	{ }
};

static struct platform_driver rpkbd_driver = {
	.probe = rpkbd_probe,
	.driver = {
		.name = "rp2350-kbd",
		.of_match_table = rpkbd_of_match,
		.suppress_bind_attrs = true,
		.dev_groups = rpkbd_groups,
	},
};
builtin_platform_driver(rpkbd_driver);
