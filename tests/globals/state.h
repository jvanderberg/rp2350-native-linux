struct node {
    struct node *next;
    unsigned value;
};

struct state {
    struct node *head;
    unsigned seed, count;
};
extern struct state fixed_state, got_state;
typedef unsigned workload(unsigned);
#define DECLARE(prefix) extern workload prefix##_walk, prefix##_update, prefix##_batch
DECLARE(fixed);
DECLARE(got);
DECLARE(direct);
DECLARE(low);
