/* dyn.c: the drop of a Box<dyn Trait> through its vtable (plan 3.4). */
#include "rsrt_impl.h"

void rs_box_dyn_drop(void *p, const rs_vtable *vt)
{
	if (vt->drop)
		vt->drop(p);
	rs_dealloc(p, vt->size, vt->align);
}
