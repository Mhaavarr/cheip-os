// SPDX-License-Identifier: GPL-2.0-only
/*
 * realme XT (RMX1921): /proc/oppoVersion, the board information the
 * bootloader leaves in shared memory (SMEM item 135, "ProjectInfoCDTType" in
 * the stock 4.9 kernel's include/soc/oppo/oppo_project.h).
 *
 * The stock vendor programs read it, among them rmt_storage, which builds
 * the modem's board-specific NV (radio calibration choice, SAR) from
 * prjVersion, modemType, operatorName and pcbVersion. Read only: nothing is
 * written to shared memory.
 */
#include <linux/module.h>
#include <linux/proc_fs.h>
#include <linux/seq_file.h>
#include <linux/soc/qcom/smem.h>

#define SMEM_PROJECT	135
#define OCPCOUNTMAX	4

struct project_info_cdt {
	u32 nproject;
	u8 nmodem;
	u8 noperator;
	u8 npcbversion;
	u8 noppobootmode;
	u8 npmicocp[OCPCOUNTMAX];
} __packed;

static struct project_info_cdt info;
static size_t raw_size;
static u8 raw[64];
static struct proc_dir_entry *dir;

enum { PRJ, PRJNAME, MODEM, OPERATOR, PCB, BOOTMODE, OCP, RAW };

static int show(struct seq_file *m, void *v)
{
	switch ((long)m->private) {
	case PRJ:
	case PRJNAME:
		seq_printf(m, "%u\n", info.nproject);
		break;
	case MODEM:
		seq_printf(m, "%u\n", info.nmodem);
		break;
	case OPERATOR:
		seq_printf(m, "%u\n", info.noperator);
		break;
	case PCB:
		seq_printf(m, "%u\n", info.npcbversion);
		break;
	case BOOTMODE:
		seq_printf(m, "%u\n", info.noppobootmode);
		break;
	case OCP:
		seq_printf(m, "%u %u %u %u\n", info.npmicocp[0], info.npmicocp[1],
			   info.npmicocp[2], info.npmicocp[3]);
		break;
	case RAW:
		seq_hex_dump(m, "", DUMP_PREFIX_OFFSET, 16, 1, raw,
			     min(raw_size, sizeof(raw)), false);
		break;
	}
	return 0;
}

static int open_entry(struct inode *inode, struct file *file)
{
	return single_open(file, show, pde_data(inode));
}

static const struct proc_ops entry_ops = {
	.proc_open = open_entry,
	.proc_read = seq_read,
	.proc_lseek = seq_lseek,
	.proc_release = single_release,
};

static int __init oppo_project_init(void)
{
	static const struct { const char *name; long id; } entries[] = {
		{ "prjVersion", PRJ }, { "prjName", PRJNAME },
		{ "modemType", MODEM }, { "operatorName", OPERATOR },
		{ "pcbVersion", PCB }, { "oppoBootmode", BOOTMODE },
		{ "ocp", OCP }, { "smemRaw", RAW },
	};
	void *p;
	int i;

	p = qcom_smem_get(QCOM_SMEM_HOST_ANY, SMEM_PROJECT, &raw_size);
	if (IS_ERR(p)) {
		pr_err("oppo-project: SMEM item %d not found (%ld)\n", SMEM_PROJECT, PTR_ERR(p));
		return PTR_ERR(p);
	}
	memcpy(raw, p, min(raw_size, sizeof(raw)));
	memcpy(&info, raw, min(raw_size, sizeof(info)));
	pr_info("oppo-project: project %u modem %u operator %u pcb %u (SMEM %zu bytes)\n",
		info.nproject, info.nmodem, info.noperator, info.npcbversion, raw_size);

	dir = proc_mkdir("oppoVersion", NULL);
	if (!dir)
		return -ENOMEM;
	for (i = 0; i < ARRAY_SIZE(entries); i++)
		proc_create_data(entries[i].name, 0444, dir, &entry_ops, (void *)entries[i].id);
	return 0;
}

static void __exit oppo_project_exit(void)
{
	proc_remove(dir);
}

module_init(oppo_project_init);
module_exit(oppo_project_exit);
MODULE_DESCRIPTION("realme XT /proc/oppoVersion from SMEM");
MODULE_LICENSE("GPL");
