/* QEMU TCG plugin: counts the instructions between two addresses.
 *
 * Each time execution passes from `start` to `stop`, one line with the number
 * of instructions from the one at `start` up to the one before `stop` is
 * written to `out`. See count.sh for the build and the arguments. */
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <qemu-plugin.h>

QEMU_PLUGIN_EXPORT int qemu_plugin_version = QEMU_PLUGIN_VERSION;

static uint64_t executed, at_start, start_pc, stop_pc;
static int inside;
static FILE *out;

static void on_start(unsigned int cpu, void *data)
{
    at_start = executed;
    inside = 1;
}

static void on_stop(unsigned int cpu, void *data)
{
    if (inside) {
        fprintf(out, "%" PRIu64 "\n", executed - at_start);
    }
    inside = 0;
}

static void on_translate(qemu_plugin_id_t id, struct qemu_plugin_tb *tb)
{
    for (size_t i = 0; i < qemu_plugin_tb_n_insns(tb); i++) {
        struct qemu_plugin_insn *insn = qemu_plugin_tb_get_insn(tb, i);
        uint64_t pc = qemu_plugin_insn_vaddr(insn);
        if (pc == start_pc) {
            qemu_plugin_register_vcpu_insn_exec_cb(insn, on_start, QEMU_PLUGIN_CB_NO_REGS, NULL);
        }
        if (pc == stop_pc) {
            qemu_plugin_register_vcpu_insn_exec_cb(insn, on_stop, QEMU_PLUGIN_CB_NO_REGS, NULL);
        }
        qemu_plugin_register_vcpu_insn_exec_inline(insn, QEMU_PLUGIN_INLINE_ADD_U64, &executed, 1);
    }
}

static void on_exit_(qemu_plugin_id_t id, void *data)
{
    fclose(out);
}

QEMU_PLUGIN_EXPORT int qemu_plugin_install(qemu_plugin_id_t id, const qemu_info_t *info,
                                           int argc, char **argv)
{
    for (int i = 0; i < argc; i++) {
        char *value = strchr(argv[i], '=');
        if (!value) {
            return 1;
        }
        value++;
        /* Bit 0 of a function's address marks Thumb code. */
        if (!strncmp(argv[i], "start=", 6)) {
            start_pc = strtoull(value, NULL, 0) & ~1ull;
        } else if (!strncmp(argv[i], "stop=", 5)) {
            stop_pc = strtoull(value, NULL, 0) & ~1ull;
        } else if (!strncmp(argv[i], "out=", 4)) {
            out = fopen(value, "w");
        }
    }
    if (!start_pc || !stop_pc || !out) {
        return 1;
    }
    qemu_plugin_register_vcpu_tb_trans_cb(id, on_translate);
    qemu_plugin_register_atexit_cb(id, on_exit_, NULL);
    return 0;
}
