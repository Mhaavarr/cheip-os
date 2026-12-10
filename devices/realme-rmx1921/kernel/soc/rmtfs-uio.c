// SPDX-License-Identifier: GPL-2.0-only
/*
 * realme XT (RMX1921): the modem's remote storage memory as a UIO device
 * named "rmtfs", version "1.0", as the stock (msm_sharedmem) kernel offered
 * it. realme's own vendor/bin/rmt_storage finds the buffer it shares with the
 * modem this way (/sys/class/uio/uioN/{name,version,maps/map0}); the
 * mainline qcom_rmtfs_mem driver keeps owning the memory and assigning it to
 * the modem, this only lets userspace map the same region.
 */
#include <linux/module.h>
#include <linux/of.h>
#include <linux/of_reserved_mem.h>
#include <linux/platform_device.h>
#include <linux/uio_driver.h>

static struct platform_device *pdev;
static struct uio_info info = {
	.name = "rmtfs",
	.version = "1.0",
	.irq = UIO_IRQ_NONE,
};

static int __init rmtfs_uio_init(void)
{
	struct device_node *np;
	struct reserved_mem *rmem;
	int ret;

	np = of_find_compatible_node(NULL, NULL, "qcom,rmtfs-mem");
	if (!np)
		return -ENODEV;
	rmem = of_reserved_mem_lookup(np);
	of_node_put(np);
	if (!rmem)
		return -ENODEV;

	pdev = platform_device_register_simple("cheip-rmtfs-uio", -1, NULL, 0);
	if (IS_ERR(pdev))
		return PTR_ERR(pdev);

	info.mem[0].name = "rmtfs";
	info.mem[0].addr = rmem->base;
	info.mem[0].size = rmem->size;
	info.mem[0].memtype = UIO_MEM_PHYS;
	ret = uio_register_device(&pdev->dev, &info);
	if (ret) {
		platform_device_unregister(pdev);
		return ret;
	}
	pr_info("rmtfs-uio: %pa, %pa bytes\n", &rmem->base, &rmem->size);
	return 0;
}

static void __exit rmtfs_uio_exit(void)
{
	uio_unregister_device(&info);
	platform_device_unregister(pdev);
}

module_init(rmtfs_uio_init);
module_exit(rmtfs_uio_exit);
MODULE_DESCRIPTION("realme XT rmtfs memory as UIO for the stock rmt_storage");
MODULE_LICENSE("GPL");
