// SPDX-License-Identifier: GPL-2.0-only
/*
 * realme XT (RMX1921): the modem's shared buffers as UIO devices, as the
 * stock (msm_sharedmem) kernel offered them: client 1 as "rmtfs" and client
 * 4 as "oembackup" (realme's NV backup buffer), version "1.0". realme's own
 * vendor/bin/rmt_storage finds them as /sys/class/uio/uioN/{name,version,
 * maps/map0}. The mainline qcom_rmtfs_mem driver keeps owning the memory and
 * assigning it to the modem; this only lets userspace map the same regions.
 */
#include <linux/module.h>
#include <linux/of.h>
#include <linux/of_reserved_mem.h>
#include <linux/platform_device.h>
#include <linux/uio_driver.h>

#define MAX_BUFS 4

static struct platform_device *pdev;
static struct uio_info infos[MAX_BUFS];
static int nbufs;

static const char *client_name(u32 id)
{
	switch (id) {
	case 1:
		return "rmtfs";
	case 4:
		return "oembackup";
	default:
		return NULL;
	}
}

static int __init rmtfs_uio_init(void)
{
	struct device_node *np = NULL;
	int ret;

	pdev = platform_device_register_simple("cheip-rmtfs-uio", -1, NULL, 0);
	if (IS_ERR(pdev))
		return PTR_ERR(pdev);

	while ((np = of_find_compatible_node(np, NULL, "qcom,rmtfs-mem")) && nbufs < MAX_BUFS) {
		struct reserved_mem *rmem = of_reserved_mem_lookup(np);
		struct uio_info *info = &infos[nbufs];
		const char *name;
		u32 id;

		if (!rmem || of_property_read_u32(np, "qcom,client-id", &id))
			continue;
		name = client_name(id);
		if (!name)
			continue;
		info->name = name;
		info->version = "1.0";
		info->irq = UIO_IRQ_NONE;
		info->mem[0].name = name;
		info->mem[0].addr = rmem->base;
		info->mem[0].size = rmem->size;
		info->mem[0].memtype = UIO_MEM_PHYS;
		ret = uio_register_device(&pdev->dev, info);
		if (ret) {
			pr_err("rmtfs-uio: %s: %d\n", name, ret);
			continue;
		}
		pr_info("rmtfs-uio: %s (client %u) %pa, %pa bytes\n", name, id, &rmem->base, &rmem->size);
		nbufs++;
	}
	of_node_put(np);
	if (!nbufs) {
		platform_device_unregister(pdev);
		return -ENODEV;
	}
	return 0;
}

static void __exit rmtfs_uio_exit(void)
{
	while (nbufs--)
		uio_unregister_device(&infos[nbufs]);
	platform_device_unregister(pdev);
}

module_init(rmtfs_uio_init);
module_exit(rmtfs_uio_exit);
MODULE_DESCRIPTION("realme XT modem shared buffers as UIO for the stock rmt_storage");
MODULE_LICENSE("GPL");
